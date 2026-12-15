import SwiftUI
import AVKit
#if os(macOS)
import AppKit
#endif

/// `home` is the first screen of the desk: the destinations, in the middle
/// of the window. Back returns to it, screen after screen.
private enum FluxPage: Equatable { case home, catalogue, series, player, settings }

/// Settings page requested by the dock, a notice or the welcome screen. A new
/// revision reopens the page even when the settings are already on screen.
private struct DeskSettingsRequest: Equatable {
    var revision = UUID()
    var page: PlaybackSettingsView.Page?
    var sourceEditor: PlaybackSettingsView.SourceEditor?
    var folderID: String?
}

/// A submitted search may still be filtering. Retain its browsing context, not
/// an item from the previous result set, until the current results are ready.
private struct CatalogFocusRequest: Equatable {
    let sourceID: UUID?
    let kind: IPTVMediaKind
    let query: String
    let group: String?
    let presetID: String?
    let resumeOnly: Bool
    let countryCodes: Set<String>
}

#if os(tvOS)
/// Restoration can finish filtering before its lazy grid cell is mounted or
/// the native focus engine has made its initial choice (often a search field).
private struct BrowseRestoreFocusRequest {
    let revision: UUID
    let context: CatalogFocusRequest
    let targetID: String
}

/// The titles, channels and keys whose cell exists on screen, for the
/// handlers of a move: held, not observed, as nothing is drawn from it.
/// Counted, not a set: when a row is rebuilt (the sleeves go from five to
/// seven a row while the screen settles), the cell that takes over a title
/// appears before the one it replaces disappears, and a set lost the title
/// with the cell that left. On an Apple TV HD the register then knew 5 of
/// the 21 sleeves on screen: 8 moves of the remote out of 10 were taken from
/// the system, and each paid for a scroll and a rebuild of the screen
/// (traced on Chambre, 2 December).
@MainActor private final class FluxMountedTargets {
    private var cells: [String: Int] = [:]

    func appeared(_ id: String) { cells[id, default: 0] += 1 }
    func disappeared(_ id: String) {
        guard let count = cells[id] else { return }
        cells[id] = count > 1 ? count - 1 : nil
    }
    /// Its cell left with its page: the one that returns will say so.
    func forget(_ id: String) { cells[id] = nil }
    func contains(_ id: String) -> Bool { cells[id] != nil }
}
#endif

#if os(macOS) || os(tvOS)
/// The home screen and the catalogue stay in their place, out of sight, under
/// what was opened from them: Back finds them as they were, where each of them
/// was made again from nothing. While nobody sees them they are not drawn
/// again either, whatever moves in the player: their number stands still.
/// Held, not observed: the desk asks for it as it is drawn.
@MainActor private final class DeskScreens {
    private var homeTurn = 0, catalogueTurn = 0
    /// The catalogue was on the screen, or is still there under something.
    private(set) var holdsCatalogue = false
    /// What the shelves of the home screen were last made for, on the way back
    /// from a title: the screen that returns need not make them again.
    var shelves: FluxScreen.HomeContents?

    // The shelves mounted behind the current one also receive guide ticks.
    // Their stars only depend on catalogue identities and saved favourites.
    private struct StarContext: Equatable {
        let source: UUID?
        let revision: UUID
        let profile: UUID
        let lists: [FavoritePreset]
        let sections: [DockSection]
    }
    private var starContext: StarContext?
    private var stars: [HomePlace: (shelf: HomeShelf, ids: Set<String>)] = [:]

    func favorites(on shelf: HomeShelf, at place: HomePlace, in library: IPTVLibrary) -> Set<String> {
        let context = StarContext(source: library.selectedSourceID, revision: library.browsingRevision,
                                  profile: library.personalRevision, lists: library.presets.lists,
                                  sections: library.dockShelf.sections)
        if starContext != context || !library.browsingCatalogReady {
            starContext = library.browsingCatalogReady ? context : nil
            stars.removeAll(keepingCapacity: true)
        }
        if let saved = stars[place], saved.shelf == shelf { return saved.ids }
        var ids = Set<String>()
        for group in shelf.groups {
            for tile in group.tiles {
                if let item = tile.item, library.isFavorite(item) { ids.insert(item.id) }
            }
        }
        if starContext != nil {
            if stars.count >= 12 { stars.removeAll(keepingCapacity: true) }
            stars[place] = (shelf, ids)
        }
        return ids
    }

    private var resumeIDs: (source: UUID?, revision: Int, ids: [String])?

    func unfinished(_ playback: PlaybackController, source: UUID?) -> [String] {
        let revision = playback.historyRevision
        if let resumeIDs, resumeIDs.source == source, resumeIDs.revision == revision { return resumeIDs.ids }
        let origin = source?.uuidString
        let entries = playback.history.entries.values.lazy.filter { $0.resumable && $0.mayBelong(to: origin) }
            .sortedPrefix(12) { $0.updated > $1.updated }
        let ids = entries.map(\.id)
        resumeIDs = (source, revision, ids)
        return ids
    }

    // The icon and the open folder share the same first eight titles.
    private struct ListPreview {
        let list: FavoritePreset
        let order: [String]?
        let sourceID: UUID?
        let revision: UUID
        let profile: UUID
        let locale: Locale
        let items: [IPTVItem]
    }
    private var previews: [ListPreview] = []

    func preview(_ list: FavoritePreset, in library: IPTVLibrary, limit: Int) -> [IPTVItem] {
        let revision = library.browsingRevision, profile = library.personalRevision
        let order = library.listOrder(list.id), sourceID = library.selectedSourceID
        let locale = Locale.current
        if let last = previews.last, last.revision != revision || last.profile != profile || last.locale != locale {
            previews.removeAll(keepingCapacity: true)
        }
        if let index = previews.firstIndex(where: { $0.list.id == list.id }) {
            let kept = previews[index]
            if kept.sourceID == sourceID, kept.list == list, kept.order == order {
                return Array(kept.items.prefix(limit))
            }
            previews.remove(at: index)
        }
        let count = max(8, limit)
        var items: [IPTVItem] = []
        if let order {
            // Missing titles should not leave holes in an ordered list.
            for id in order {
                if let item = library.catalogItem(id: id) { items.append(item) }
                if items.count == count { break }
            }
        } else {
            items = list.itemIDs.lazy.compactMap { library.catalogItem(id: $0) }
                .sortedPrefix(count) { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
        }
        guard library.browsingCatalogReady else { return Array(items.prefix(limit)) }
        if previews.count >= 12 { previews.removeFirst() }
        previews.append(ListPreview(list: list, order: order, sourceID: sourceID, revision: revision, profile: profile, locale: locale, items: items))
        return Array(items.prefix(limit))
    }

    func home(shown: Bool) -> Int {
        if shown { homeTurn &+= 1 }
        return homeTurn
    }
    func catalogue(shown: Bool) -> Int {
        if shown { catalogueTurn &+= 1 }
        return catalogueTurn
    }
    /// - Parameter covered: what stands over it lets it wait. One that was not
    ///   on the screen before is not made for that.
    func placesCatalogue(shown: Bool, covered: Bool) -> Bool {
        holdsCatalogue = shown || (covered && holdsCatalogue)
        return holdsCatalogue
    }
}
#endif

#if FLUX_CATALOG_UI_TESTING
struct CatalogSearchFocusSnapshot {
    let focusID: String?
    let nativeFocusID: String?
    let query: String
    let filtering: Bool
    let pending: Bool
    let heldItemID: String?
    /// True in the report that follows the last key of a scenario: a long
    /// path on a slow machine is not over after a delay chosen in advance.
    var keysPlayed = false
}

/// How many times longer the delays of the screen last under a remote flow
/// on a slow machine. The commands of the player stay five seconds, the
/// banner of a channel four, its list twelve; a hosted machine answers the
/// bench three times more slowly than a Mac, and now and then not at all
/// for several seconds: a flow written at the pace of a hand could not
/// always act within them there. One wherever nothing asks otherwise, and
/// the application never reads it.
enum FluxFixturePatience {
    static let factor: Double = {
        let asked = Double(ProcessInfo.processInfo.environment["FLUX_UI_PATIENCE"] ?? "") ?? 1
        return min(10, max(1, asked))
    }()
}
#endif

/// The selection of the screen: the control the remote or the keys rest
/// on, and the title shown beside the list. It is kept out of the state of
/// the screen so that a move of the remote from one title to another on a
/// television rebuilds only the views that show it: the list shows the focus
/// itself. Any other change of the selection rebuilds the screen, as before.
@MainActor private final class FluxBrowseSelection: ObservableObject {
    var focusID: String?
    var previewID: String?
    var previewItem: IPTVItem?
    /// The focus that the handlers of a move have last seen.
    var handledFocusID: String?
    /// How many moves did not rebuild the screen: read with the focus by
    /// the handlers of a move, which would otherwise miss a return to the
    /// control they saw last.
    private(set) var quietMoves = 0

    init(focusID: String?, previewID: String? = nil, previewItem: IPTVItem? = nil) {
        self.focusID = focusID
        self.previewID = previewID
        self.previewItem = previewItem
        handledFocusID = focusID
    }

    func movedQuietly() { quietMoves &+= 1 }
    /// Tells the views that show the selection.
    func changed() { objectWillChange.send() }
}

/// What the list over the picture knows of the remote. Nothing observes it: the rows show the
/// focus of the system themselves.
@MainActor private final class ZapRemote {
    /// The channel or the episode OK will show, on a television.
    var focusID: String?
    /// The row that is asked to take the remote, and the one that really has it.
    var request: String?
    var requestTask: Task<Void, Never>?
    var native: String?
    /// The season tab of the banner that really has the remote.
    var tab: Int?
    /// The focus the banner of the episodes last saw.
    var bannerLast: String?

    init(focusID: String? = nil) { self.focusID = focusID }
}

/// A view that shows the selection, rebuilt when it changes.
private struct FluxBrowseReader<Content: View>: View {
    @ObservedObject var selection: FluxBrowseSelection
    @ViewBuilder let content: () -> Content
    @Environment(\.fluxAway) private var away

    var body: some View { FluxHeld(away: away, content: content).equatable() }
}

/// What shows programmes: drawn again when they come, alone.
private struct GuideProgressReader<Content: View>: View {
    @ObservedObject var progress: GuideProgress
    @ViewBuilder let content: () -> Content
    @Environment(\.fluxAway) private var away

    var body: some View { FluxHeld(away: away, content: content).equatable() }
}

/// On a screen that waits behind another one, what follows the selection or
/// the guide stays as it was drawn: the remote that walks the channels over
/// the picture woke the home screen at each press. It is drawn again when its
/// screen comes back in front.
private struct FluxHeld<Content: View>: View, Equatable {
    let away: Bool
    let content: () -> Content

    static func == (left: Self, right: Self) -> Bool { left.away && right.away }
    var body: some View { content() }
}

#if os(macOS) || os(tvOS)
/// The three arrangements of the line above the catalogue, widest first: on
/// one line with what the screen holds under its name, on one line without
/// it, and on two lines in a narrow column.
enum DeskTopBandArrangement { case wide, tight, stacked }

/// The widths the line above the catalogue is chosen by, in points of the desk.
struct DeskTopBandFit: Equatable {
    static let spacing: CGFloat = 14
    static let edge: CGFloat = 3
    static let titleLimit: CGFloat = 290
    static let wideSearch: CGFloat = 250
    static let tightSearch: CGFloat = 200

    /// What the line is given.
    var width: CGFloat = 0
    /// What the name asks for with what the screen holds under it, and alone.
    var titled: CGFloat = 0
    var bare: CGFloat = 0
    /// What the keys at the end of the line ask for.
    var actions: CGFloat = 0

    /// The first arrangement whose ideal width fits, as `ViewThatFits` read
    /// them: the name up to its limit, the search at its ideal width, a
    /// spacer that asks for nothing, the keys, and what stands between them.
    var arrangement: DeskTopBandArrangement {
        guard width > 0, titled > 0, bare > 0, actions > 0 else { return .wide }
        func line(_ title: CGFloat, _ search: CGFloat) -> CGFloat {
            2 * Desk.pt(Self.edge) + min(Desk.pt(Self.titleLimit), title) + Desk.pt(search) + actions + 3 * Desk.pt(Self.spacing)
        }
        if line(titled, Self.wideSearch) <= width + 0.5 { return .wide }
        if line(bare, Self.tightSearch) <= width + 0.5 { return .tight }
        return .stacked
    }
}

/// Shows the line above the catalogue in the first of its arrangements that
/// fits. `ViewThatFits` did it by building the arrangements it does not show
/// again every time the screen is laid out, and each holds the search field:
/// on an Apple TV HD, a third to a half of the main thread's time in a move
/// that scrolls the sleeves, in the opening of a fiche and in the return
/// from a film went to creating UIKit text fields and discarding them
/// (stacks sampled on Chambre, 2 December). Here the name is measured by two
/// hidden copies, the keys where they stand, and nothing is built to choose.
private struct DeskTopBandChooser<Title: View, Line: View>: View {
    let titled: Title
    let bare: Title
    @ViewBuilder let line: (DeskTopBandArrangement, @escaping (CGFloat) -> Void) -> Line
    @State private var fit = DeskTopBandFit()

    var body: some View {
        line(fit.arrangement) { width in if abs(fit.actions - width) > 0.5 { fit.actions = width } }
            .frame(maxWidth: .infinity, alignment: .leading)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width in
                if abs(fit.width - width) > 0.5 { fit.width = width }
            }
            .background(alignment: .topLeading) {
                ZStack(alignment: .topLeading) {
                    titled.fixedSize().onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width in
                        if abs(fit.titled - width) > 0.5 { fit.titled = width }
                    }
                    bare.fixedSize().onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width in
                        if abs(fit.bare - width) > 0.5 { fit.bare = width }
                    }
                }
                .hidden().allowsHitTesting(false).accessibilityHidden(true)
            }
    }
}
#endif

/// What the handlers of a move of the focus watch.
private struct FluxFocusChange: Equatable {
    let id: String?
    let quietMoves: Int
}

/// Pointer motion and remote repeats extend the same wait. Leaving a list
/// can shorten it, in which case the earlier wake-up must replace it.
@MainActor private final class PlayerIdleTimer {
    private var delay: UInt64 = 0
    private var deadline = ContinuousClock.now
    private var task: Task<Void, Never>?

    func cancel() {
        task?.cancel()
        task = nil
    }

    func arm(after nanoseconds: UInt64, action: @escaping @MainActor () -> Void) {
        let next = ContinuousClock.now.advanced(by: .nanoseconds(nanoseconds))
        if delay != nanoseconds { cancel() }
        delay = nanoseconds
        deadline = next
        guard task == nil else { return }
        task = Task { @MainActor in
            while !Task.isCancelled {
                let wake = deadline
                do { try await Task.sleep(until: wake, clock: .continuous) } catch { return }
                guard !Task.isCancelled else { return }
                if wake < deadline { continue }
                task = nil
                action()
                return
            }
        }
    }
}

/// One living-room UI for Mac and Apple TV. All actual tvOS navigation
/// uses the OS focus engine; the Mac simulator and gamepad use the shared focus grid.
///
/// The focus of the system is owned by `ContentView`, the window above this
/// screen: a view is rebuilt each time a focus it owns moves, and this one
/// holds the whole catalogue. Here that focus is a binding, written to send
/// the remote somewhere and read when something happens, never to draw.
struct FluxScreen: View, Equatable {
    let nativeFocus: FocusState<String?>.Binding
    /// Where the window tells this screen that the focus has moved.
    let focusRelay: FluxFocusRelay
    private var systemFocus: String? {
        get { nativeFocus.wrappedValue }
        nonmutating set { nativeFocus.wrappedValue = newValue }
    }
    /// Nothing the window hands over changes during its life: the screen
    /// is rebuilt by its own state alone.
    nonisolated static func == (left: FluxScreen, right: FluxScreen) -> Bool { true }
    @EnvironmentObject private var library: IPTVLibrary
    @EnvironmentObject private var playback: PlaybackController
    #if !FLUX_CATALOG_UI_TESTING
    @State private var page: FluxPage = .home
    #else
    @State private var page: FluxPage = .catalogue
    #endif
    private var group: String? {
        get { library.group }
        nonmutating set { library.group = newValue }
    }
    private var continueOnly: Bool {
        get { library.continueOnly }
        nonmutating set { library.continueOnly = newValue }
    }
    @State private var addingSource = false
    @State private var editingSource: IPTVSource?
    @State private var presetEditor: PresetEditor?
    @State private var deletingPreset: FavoritePreset?
    @State private var afterListsDismiss: (() -> Void)?
    @State private var itemOptions: IPTVItem?
    /// How the titles stand, chosen beside them (`CatalogDisplayPanel`).
    @State private var displayPanel = false
    /// The title whose versions, collections and corrections are shown.
    @State private var personalItem: IPTVItem?
    /// What its provider gave under its number when it was chosen, before the panel that leads to it.
    @State private var personalMark: String?? = nil
    @State private var itemOptionsMark: String?
    @State private var favoriteFeedback: String?
    @State private var favoriteFeedbackTask: Task<Void, Never>?
    @State private var entranceItem: IPTVItem?
    @State private var entranceExpanded = false
    @State private var entranceTask: Task<Void, Never>?
    @State private var showingSources = false
    @State private var personalSearchShown = false
    @State private var showingLists = false
    @State private var showingSearch = false
    @State private var showingEngines = false
    @State private var diagnosticSettings = false
    @State private var showRemote = false
    @FluxSetting("fluxiptv.remoteAppearance") private var remoteAppearance: RemoteAppearance = .black
    @FluxSetting(FluxAppearance.glassKey) private var richGlass = FluxAppearance.richDefault
    @FluxSetting(FluxAppearance.motionKey) private var focusMotion = FluxAppearance.motionDefault
    @FluxSetting(FluxAppearance.artworkKey) private var artworkEnabled = true
    @FluxSetting(FluxAppearance.densityKey) private var density = "cinema"
    @FluxSetting(CatalogLook.storageKey) private var catalogLook = CatalogLook.defaultValue
    @FluxSetting(CatalogSpacing.storageKey) private var catalogSpacing = CatalogSpacing.defaultValue
    /// The panels of the desk folded away, section by section (0.9.12).
    @FluxSetting(DeskFolds.storageKey) private var deskFolds = DeskFolds()
    @State private var remoteNavigationActive = false
    #if os(tvOS)
    /// P8 (mission 0.9.64, 11/12 — « ameliore la fluidité sur les machines
    /// faibles », David ; les pauses mesurées sur l'Apple TV HD « Chambre »,
    /// puis la préchauffe corrigée par le banc de Claude, 11/12 au soir) : la
    /// fiche d'un film et la fiche d'une série montent une fois, cachées,
    /// derrière l'écran, au repos — leurs types s'instancient avant la
    /// première ouverture, qui paie ~1 s sur un cœur d'A8 ; la préchauffe la
    /// descend à 616 ms (banc de Claude sur « Chambre », 11/12 au soir). C'est
    /// le défaut sur une machine modeste (le même critère que P3) ;
    /// FLUX_P8_PRECHAUFFE=1 la force sur toute machine et FLUX_P8_PRECHAUFFE=0
    /// l'éteint, pour que le banc compare avec et sans.
    /// Une Apple TV livrée qui n'est pas modeste ne la pose jamais : rien ne
    /// monte, rien ne change.
    private static let p8Prechauffe: Bool = {
        guard let posed = ProcessInfo.processInfo.environment["FLUX_P8_PRECHAUFFE"] else { return FluxGraphics.device.modest }
        return posed == "1"
    }()
    /// Once per launch: the task is armed once, and the flags never come back down.
    @State private var p8PreheatArmed = false
    @State private var p8PreheatMounted = false
    /// The hidden fiches unmount two seconds after their mount (banc de
    /// Claude, 11/12 au soir) : les types, les métadonnées et les conformités
    /// instanciés restent au processus ; démontés, ils ne se redessinent plus
    /// à chaque mouvement de la télécommande. L'attente l'emploie aussi : une
    /// fiche ouverte avant le montage lève le drapeau, et la préchauffe ne se
    /// lance pas — son ouverture instancierait les types de toute façon.
    @State private var p8PreheatDone = false
    /// Une source fixe pour les deux fiches cachées (banc de Claude, 11/12 au
    /// soir) : un UUID() neuf à chaque rendu changeait le titre caché et les
    /// faisait redessiner à chaque mouvement.
    private static let p8PreheatSource = UUID()
    #endif
    #if os(macOS)
    @State private var hoveredCatalogItemID: String?
    @State private var livePlayerOpenedWithKeyboard = false
    /// The keyboard in the settings: the screen gives it to them from the dock.
    @State private var settingsKeys = DeskKeys()
    /// The window itself has its keys (`giveKeysBack`).
    @State private var windowHoldsKeys = false
    #endif
    @State private var showingGroups = false
    #if os(macOS) || os(tvOS)
    @State private var programmeGuide: ProgrammeGuideRequest?
    @State private var showingLiveGuide = false
    @State private var guideController = ProgrammeGuideController()
    /// That of the guide that opens above a screen: the one beside the column may be open under it.
    @State private var overGuide = ProgrammeGuideController()
    /// What the home screen shows above its bar, and what it remembers of it.
    @StateObject private var homeShelves = HomeShelfModel()
    @State private var homeMemory = HomeShelfMemory()
    /// The destination that the home screen describes: the one pointed at or
    /// selected last, or the one that what the user keeps in the bar belongs
    /// to. Its pictures stand behind.
    @State private var homeDestination: FluxDockItem?
    /// What stands in large above the bar: that destination, or what an icon
    /// of the user leads to (David, 14/12).
    @State private var homePlace: HomePlace?
    /// The places whose shelves were shown, kept mounted.
    @State private var homeVisited: [HomePlace] = []
    /// The tile of the shelf that the pointer is on.
    @State private var homeTileHover: HomeTileFocus?
    /// The tile of the home screen whose title is open: Back comes home, on it.
    @State private var homeReturn: HomeTileFocus?
    /// The tile whose options are open, and the one that the guide was opened from: what they
    /// open comes home too, on it.
    @State private var itemHomeTile: HomeTile?
    @State private var guideOrigin: HomeTileFocus?
    /// That title is of another kind than the last section: it opens once its
    /// section has been chosen, in the next update.
    @State private var shortcutTask: Task<Void, Never>?
    private var homeOpens: Bool { shortcutTask != nil && homeReturn != nil }
    @State private var screens = DeskScreens()
    @State private var guideWatchItem: IPTVItem?
    #endif
    @State private var showingCountries = false
    @State private var showingNavigationMenu = false
    private var groupSearch: String {
        get { library.groupSearch }
        nonmutating set { library.groupSearch = newValue }
    }
    @State private var liveSidebarVisible = false
    @State private var browserHeight: CGFloat = 900
    /// The axis chosen with the button of the catalogue; nil, the standard
    /// one of the dock (`CatalogScrollAxis.standard`).
    @FluxSetting(CatalogScrollAxis.storageKey) private var catalogAxisChoice: CatalogScrollAxis?
    private var catalogScrollAxis: CatalogScrollAxis {
        catalogAxisChoice ?? .standard(dockShown: dockShown)
    }
    @FluxSetting(CatalogOrder.storageKey) private var catalogOrder: CatalogOrder = .provider
    @FluxSetting(CatalogGrouping.storageKey) private var catalogGrouping = CatalogGrouping.defaultValue
    @FluxSetting(CatalogSleeveNames.storageKey) private var sleeveNames = CatalogSleeveNames.defaultValue
    @FluxSetting(CatalogGroupOrder.storageKey) private var catalogGroupOrder = CatalogGroupOrder.defaultValue
    @State private var catalogHorizontalRows = 2
    /// The toggle keeps focus until Down returns to this exact title.
    @State private var catalogAxisReturnID: String?
    @State private var catalogDirectionOriginID: String?
    @State private var catalogDockReturnID: String?
    @State private var shortcutDockVisible = false
    @State private var measuredSideDockWidth: CGFloat?
    /// Height of the banner and the sleeves of the films and the series, as
    /// laid out: the sleeves are sized so that two whole rows stand there.
    @State private var catalogueAreaHeight: CGFloat = 0
    /// The frame of the tiles of the channels, as measured (0.9.18).
    @State private var liveChannelArea: CGSize = .zero
    @FocusState private var liveGroupSearchFocus: Bool
    /// Kept, not watched: each change of the preview would rebuild the whole
    /// screen. The picture and the key of its sound watch it themselves.
    @State private var livePreview = LiveTVPreviewController()
    @FluxSetting(LiveTVPreviewDelay.storageKey) private var livePreviewDelay: LiveTVPreviewDelay = LiveTVPreviewDelay.platformDefault
    @FluxSetting(LiveTVPreviewDelay.automaticKey) private var automaticLivePreview = true
    /// The language chosen in Réglages: a change of it draws the screen again.
    @Environment(\.locale) private var interfaceLocale
    @Environment(\.scenePhase) private var scenePhase
    @State private var series: IPTVItem?
    @State private var seasons: [IPTVSeason] = []
    @State private var seasonNumber: Int?
    @State private var episodesLoading = false
    @State private var episodesFailed = false
    @State private var seriesRequest = UUID()
    @State private var seriesTask: Task<Void, Never>?
    @State private var columns = 5
    @State private var compactChrome = false
    /// Held, not observed: see `FluxBrowseSelection`.
    @State private var browse = FluxBrowseSelection(focusID: "tab-live")
    /// The details and the picture of the selected title. Held, not
    /// observed: the banner and the picture behind the screen read it.
    @State private var selectionStage = SelectionStage()
    /// Read by the body: a change of the selection rebuilds the screen,
    /// unless it is a quiet move (`moveQuietly`).
    @State private var selectionEpoch = 0
    private var focusID: String? {
        get { browse.focusID }
        nonmutating set {
            guard browse.focusID != newValue else { return }
            browse.focusID = newValue
            #if os(macOS) || os(tvOS)
            if page == .home { followHome(newValue) }
            #endif
            selectionChanged()
        }
    }
    private var previewID: String? {
        get { browse.previewID }
        nonmutating set {
            guard browse.previewID != newValue else { return }
            browse.previewID = newValue
            selectionChanged()
        }
    }
    private var previewItem: IPTVItem? {
        get { browse.previewItem }
        nonmutating set {
            guard browse.previewItem != newValue else { return }
            browse.previewItem = newValue
            selectionChanged()
        }
    }
    private func selectionChanged() {
        selectionEpoch &+= 1
        browse.changed()
    }
    private var focusChange: FluxFocusChange { FluxFocusChange(id: focusID, quietMoves: browse.quietMoves) }
    private struct ResumeChoice {
        let id = UUID()
        let item: IPTVItem
        let seconds: Double
        var following = false
        #if os(macOS) || os(tvOS)
        /// Asked on the home screen, which stays under the question: the tile
        /// that asked it.
        var home: HomeTileFocus?
        #endif
    }
    @State private var resumeChoice: ResumeChoice?
    /// The question of where to resume is gone, and the answer it was given still has to run: it
    /// runs once the card has left. What waited under the question waits until then.
    @State private var resumeClosing: UUID?
    /// The seconds left before the next episode opens by itself (David, 9/12), nil when none waits.
    @State private var nextEpisodeCountdown: Int?
    @State private var nextEpisodeTask: Task<Void, Never>?
    @State private var heldItem: IPTVItem?
    @State private var heldDetails = IPTVDetails()
    @State private var heldCredits = IPTVTitleCredits()
    /// What the source answered about the title on screen, kept under that
    /// title's id: the fiche is drawn again when the answer arrives, even when
    /// the details and the credits it brings are those the list already gave,
    /// and a stale answer never reaches another title.
    @State private var heldInfo: (id: String, info: IPTVTitleInfo)?
    @State private var caseExpanded = false
    @State private var returningToCase = false
    /// An Apple TV gives the remote back to the sleeve as soon as its fiche
    /// starts to fade, while the fiche is still there (see `putCaseBack`).
    @State private var caseReleasing = false
    #if os(tvOS)
    /// The title that the remote returns to when the page over it went
    /// away (the seasons of a series, a channel that played): the system,
    /// which places the remote itself then, is pointed at it until the
    /// remote rests somewhere.
    @State private var deskReturnTarget: String?
    #endif
    @State private var caseToken = UUID()
    @State private var caseRemoteEvent: MediaDetailRemoteEvent?
    @State private var heldSeasonNumber: Int?
    /// The episode its fiche opened on. It stays: a later list, or a title marked
    /// seen, does not choose another one under the remote.
    @State private var heldEpisodeID: String?
    /// The seasons that came while one of their episodes was playing.
    @State private var lateSeasons: [IPTVSeason] = []
    @State private var pendingBrowseRestore = true
    /// A section of films or of series was opened from the home screen or
    /// from the dock: it stands on its first title, whatever title its list,
    /// which may arrive after it opened, had kept (David, 1/12).
    @State private var opensFromTheTop = false
    @State private var browseRestoreTask: Task<Void, Never>?
    #if os(tvOS)
    @State private var pendingBrowseFocus: BrowseRestoreFocusRequest?
    /// Held, not observed: see `FluxMountedTargets`.
    @State private var mountedBrowseFocusTargets = FluxMountedTargets()
    @State private var liveLiftMemory = LiveLiftMemory()
    @State private var browserHasEnteredFocus = false
    #endif
    /// The room of the home screen: an open folder of its bar is measured in it.
    @State private var homeSize: CGSize = .zero
    @State private var resumeSlice = CatalogSlice()
    @State private var caseDetailTask: Task<Void, Never>?
    @State private var caseTransitionTask: Task<Void, Never>?
    @FluxSetting(MediaThemePreferences.cinemaKey) private var cinemaTheme: VideoClubTheme = .neo90
    @FluxSetting(MediaThemePreferences.seriesKey) private var seriesTheme: VideoClubTheme = .neo90
    @FluxSetting(MediaThemePreferences.tvKey) private var tvTheme: VideoClubTheme = .neo90
    private var theme: VideoClubTheme { theme(for: library.contentKind) }
    private var environment: MediaEnvironment { MediaEnvironment(kind: library.contentKind) }
    private func theme(for kind: IPTVMediaKind) -> VideoClubTheme {
        switch kind { case .movie: cinemaTheme; case .series: seriesTheme; case .live: tvTheme }
    }
    private var themeAccent:Color {let p=theme.palette.accent;return Color(red:p.x,green:p.y,blue:p.z)}
    /// The theme of the app, which the windows take as the dock does
    /// (`FluxThemeScope`): that of all screens, or the one a screen keeps.
    @FluxSetting(FluxThemeScope.storageKey) private var themeScope: FluxThemeScope = .defaultValue
    @FluxSetting(FluxDockTheme.storageKey) private var allScreensTheme: FluxDockTheme = .defaultValue
    @FluxSetting(FluxDockThemeChoices.storageKey) private var spaceThemes = ""
    /// The windows of the screen in front, in its theme; nil keeps their glass.
    private var windowLook: FluxWindowLook? {
        #if os(macOS) || os(tvOS)
        let space = loadingCovers ? .home : currentSpace
        #else
        let space = loadingCovers ? .home : FluxSpace(kind: library.contentKind)
        #endif
        guard let chosen = themeScope.windowTheme(FluxDockThemeChoices.theme(for: space, all: allScreensTheme, stored: spaceThemes))
        else { return nil }
        let p = theme.palette
        return FluxWindowLook(theme: chosen, accent: Color(red: p.accent.x, green: p.accent.y, blue: p.accent.z),
                              second: Color(red: p.second.x, green: p.second.y, blue: p.second.z))
    }
    @State private var zapBanner = false
    @State private var zapBannerTask: Task<Void, Never>?
    @State private var dockRecentTask: Task<Void, Never>?
    @State private var programmePanel = false
    #if os(macOS) || os(tvOS)
    @State private var programmeSelection: String?
    @State private var programmeDetails: EPGProgramme?
    @State private var programmeSummaryPage = 0
    @State private var programmeFromControls = false
    #endif
    /// The channel was changed from the bare picture: the picture stays bare.
    /// Only the banner tells what the stream does, until the commands are
    /// asked for: Up and Down go on changing channel.
    @State private var zapSurfing = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// Nothing slides nor fades where the system, or the movements turned off
    /// in the settings (the mode Fluide does it), asks for none: what comes
    /// is there at once.
    private var stillMotion: Bool { reduceMotion || !focusMotion }
    @FocusState private var searchFocus: Bool
    @State private var pendingCatalogFocus: CatalogFocusRequest?
    #if !os(tvOS)
    @State private var catalogFocusTask: Task<Void, Never>?
    #endif
    @State private var cinema = false
    @State private var cinemaControls = true
    @State private var playerControlsTimer = PlayerIdleTimer()
    @State private var hoveredPlayerControls: Set<String> = []
    /// Key of the bar under the pointer.
    @State private var hoveredPlayerButton: String?
    /// Languages of the media on screen, shown in place of the bar.
    @State private var playerTracks = false
    @State private var playerWidth: CGFloat = 900
    @State private var scrubbing = false
    @Environment(\.accessibilityVoiceOverEnabled) private var voiceOverSpeaks
    /// Asked of the system at each use: the action of a row that is not drawn
    /// again would keep the answer it had when it was drawn.
    private var voiceOverEnabled: Bool {
        #if os(macOS)
        NSWorkspace.shared.isVoiceOverEnabled
        #else
        UIAccessibility.isVoiceOverRunning
        #endif
    }
    @State private var wasFullscreen = false
    #if os(macOS)
    @State private var hostWindow = FluxHostWindow()
    #endif
    @StateObject private var remoteInput = RemoteInputBridge()
    // Desk layout: dock, navigation column and panels drawn inside the window.
    @FluxSetting(FluxDockPosition.storageKey) private var dockPosition: FluxDockPosition = .defaultValue
    /// The bar under the screens; the home screen always shows its own.
    @FluxSetting(FluxDockVisibility.storageKey) private var dockShown = FluxDockVisibility.defaultValue
    /// The loupe of the dock: the name above the home bar clears its largest icon.
    @FluxSetting(FluxDockZoom.storageKey) private var dockZoom: FluxDockZoom = .defaultValue
    @FluxSetting(FluxDockItem.orderKey) private var dockOrder = ""
    /// The pictures behind each screen, `FluxBackdropChoices`.
    @FluxSetting(FluxBackdropChoices.storageKey) private var backdropChoices = ""
    @State private var favoritesMode = false
    @State private var sidebarCountries = false
    /// OK on a scope waits for its own filtered catalogue before entering it.
    @State private var columnGridRequest: CatalogFocusRequest?
    @State private var dockReturnFocus: String?
    /// Whether an arrow is a fresh press, which may cross an edge. A
    /// reference: a press does not rebuild the screen by itself.
    @State private var cadence = FluxPressCadence()
    #if os(tvOS)
    /// The strips along the edges of the screen, which leave no press of the
    /// remote without effect (`DeskEdges`). A reference: the screen is not
    /// rebuilt when they stand back or take the remote.
    @State private var deskEdges = DeskEdges()
    /// Asks the settings to take the remote on the row of their page.
    @State private var settingsPagesRequest = 0
    /// The pointer whose screens these are: through it the right edge finds
    /// what stands furthest left at the same height (`wrapAround`).
    @Environment(\.fluxPointerLayer) private var pointerLayer
    #endif
    @State private var settingsRequest = DeskSettingsRequest()
    @State private var deskWidth: CGFloat = 0
    /// Screens opened since the home screen; Back walks them in reverse.
    @State private var deskHistory = FluxNavigationHistory<FluxDockItem>()
    /// Icon of the bar of the home screen that the pointer is on.
    @State private var homeHover: String?
    /// The folder of the dock that is open above it, by its identifier.
    @State private var dockFan: String?
    #if os(macOS)
    @State private var pendingFanRow: String?
    #endif
    /// The folder that the open fan shows when it is not the one of the
    /// bar: a folder opened inside it.
    @State private var dockFanFolder: String?
    /// Which titles of a long folder the fan shows.
    @State private var dockFanPage = 0
    @State private var overflowChild: DockEntry?
    @State private var overflowPage = 0
    /// What the lists of a title were asked for: an episode chosen in its
    /// fiche, or the shortcut of the dock whose icon was held.
    @State private var itemDockExtra: DockShortcut?
    @FluxSetting(DockShelf.resumeKey) private var dockShowsResume = true
    @FluxSetting(DockShelf.recentCountKey) private var dockRecentCount = DockShelf.recentCountDefault
    #if os(tvOS)
    /// How far a thumb slides over the picture to change channel.
    @FluxSetting(ZapSlide.storageKey) private var zapSlide: ZapSlide = .defaultValue
    #endif
    @State private var homeKind: IPTVMediaKind?
    /// Settings asked for during playback: glass panels above the picture.
    @State private var playerSettings: DeskSettingsRequest?
    #if os(macOS)
    /// The studio of the appearance, over the whole window, and the control
    /// that had the keyboard before it.
    @State private var studioShelf: StudioShelf?
    @State private var studioReturnFocus: String?
    /// The item that the studio of a capture starts on.
    private var fixtureStudioStart: String?
    #endif
    /// Zones of the screen, shown by Back for a keyboard or a remote.
    @State private var zoneMode = false
    @State private var zoneFocus: DeskZone = .content
    /// The part of the screen that holds the remote, kept as the remote
    /// moves: the panels read it, not the whole screen each time.
    @State private var litPart: DeskZone?
    @FluxSetting(FluxPanelGlint.storageKey) private var panelGlint: FluxPanelGlint = .defaultValue
    /// When the Back of the bar was held down, for the release that follows.
    /// What scrolls the lists, for the requests of the focus.
    @State private var scrolls = FluxScrollHandles()
    #if os(tvOS)
    /// Control of the player that is being handed the remote, until it
    /// says it has it.
    @State private var remoteHold: String?
    /// That control has said once that it has the remote.
    @State private var remoteHoldReached = false
    /// The card the remote rested on when a handoff sent it elsewhere. A
    /// hold the system keeps declining is re-armed on that card: the engine
    /// answers a request that follows a granted move, not one that follows
    /// its own rest on a row of the column (0.9.58, measured on the
    /// simulator: five declined requests, one back to the card, the sixth
    /// granted).
    @State private var escapeOrigin: String?
    /// Two handoffs can request the same title while a fiche closes. Only
    /// the newest request may write focus or release that destination.
    @State private var remoteHoldToken = UUID()
    #endif
    /// What Back does inside a screen: by default it first hands the remote
    /// to Back on the bar (David, 26/11 at night), then leaves the screen.
    @FluxSetting(DeskBackBehavior.storageKey) private var backBehaviorRaw = DeskBackBehavior.defaultValue.rawValue
    private var backBehavior: DeskBackBehavior {
        DeskBackBehavior(rawValue: backBehaviorRaw).flatMap { DeskBackBehavior.offered.contains($0) ? $0 : nil } ?? .defaultValue
    }
    // Channel list over the picture, to change channel without leaving it.
    @State private var zapListVisible = false
    /// What the list knows of the remote, out of the state of the screen: a press in the list
    /// laid out the whole screen again, and the picture that plays under it.
    @State private var zapRemote = ZapRemote()
    #if os(tvOS)
    /// The channel or the episode OK will show. The rows show the focus of the system themselves.
    private var zapFocusID: String? {
        get { zapRemote.focusID }
        nonmutating set { zapRemote.focusID = newValue }
    }
    /// The list shows other channels: what no state of the screen says.
    @State private var zapTurn = 0
    #else
    @State private var zapFocusID: String?
    #endif
    /// The season the list of the episodes shows (David, 9/12).
    @State private var zapSeason: Int?
    /// Started in the middle of a season: the episodes before it, offered to be marked as watched.
    @State private var earlierOffer: EarlierEpisodesOffer?
    @State private var earlierOfferTask: Task<Void, Never>?
    /// The episode opened by « Suivant », « Précédent » or the countdown: it follows, nothing is offered.
    @State private var followingEpisode = false
    @State private var zapKeyboard = false
    @State private var zapListTimer = PlayerIdleTimer()
    /// Channel of the list whose row is asked to take the remote.
    private var zapFocusRequest: String? {
        get { zapRemote.request }
        nonmutating set {
            zapRemote.requestTask?.cancel()
            zapRemote.requestTask = nil
            zapRemote.request = newValue
        }
    }
    /// Channel of the row that really has it, told by the row itself.
    private var zapNativeFocus: String? {
        get { zapRemote.native }
        nonmutating set { zapRemote.native = newValue }
    }
    /// The key Chaînes opened the list: its commands return when it closes.
    @State private var zapOpenedFromKey = false
    /// The season tab of the banner that really has the remote, told by the tab itself (R3).
    private var zapTabFocus: Int? {
        get { zapRemote.tab }
        nonmutating set { zapRemote.tab = newValue }
    }
    /// The focus the banner of the episodes last saw, for the rules of its
    /// entries: the relay of the screen hears every move, in order.
    private var zapBannerLastFocus: String? {
        get { zapRemote.bannerLast }
        nonmutating set { zapRemote.bannerLast = newValue }
    }
    @State private var keyboardPointer: CGPoint?
    @State private var newListKind: IPTVMediaKind?
    @State private var newListName = ""
    // The selection is shared by the windows, the confirmation is local.
    @State private var renameListID: String?
    @State private var deleteListID: String?
    private var renamingList: Bool {
        get { renameListID != nil && renameListID == library.selectedPresetID }
        nonmutating set { renameListID = newValue ? library.selectedPresetID : nil }
    }
    private var confirmingListDeletion: Bool {
        get { deleteListID != nil && deleteListID == library.selectedPresetID }
        nonmutating set { deleteListID = newValue ? library.selectedPresetID : nil }
    }
    @State private var listNameInvalid = false
    @FocusState private var listNameFocus: Bool
    @State private var listNameRequested = false
    /// The key of a message of the library, on a television.
    @FocusState private var noticeFocus: Bool
    /// Shared by a sleeve of the catalogue and the case of its fiche.
    @Namespace private var caseNamespace

    #if FLUX_CATALOG_UI_TESTING
    private var fixtureSearchSubmission: String?
    private var fixtureSearchObservation: ((CatalogSearchFocusSnapshot) -> Void)?
    private var fixtureRestoreBrowsing = false
    /// A capture has no stream: a drawn picture stands for the one under
    /// the panels drawn above the player.
    private var fixturePictureStandIn = false
    /// Keys of a remote, sent once the screen is up.
    private var fixtureActions: [RemoteAction] = []
    /// A capture of the commands keeps them on a media that plays.
    private var fixtureHoldsControls = false
    /// A capture plays nothing: the channel list of the player is drawn as
    /// if the selected channel were on screen.
    private var fixtureZapList = false
    /// Seed only the initial selection; layout, controls and artwork remain the
    /// same production views used by the application.
    init(nativeFocus: FocusState<String?>.Binding, focusRelay: FluxFocusRelay, fixtureSelection: IPTVItem? = nil, fixtureSeasons: [IPTVSeason] = [], fixtureOpenSeason: Int? = nil, fixtureEpisodeID: String? = nil, fixtureOpenItem: Bool = false, fixtureSearchSubmission: String? = nil, fixtureSearchObservation: ((CatalogSearchFocusSnapshot) -> Void)? = nil, fixtureOpenCountries: Bool = false, fixtureRestoreBrowsing: Bool = false, fixtureSettingsPage: PlaybackSettingsView.Page? = nil, fixtureFavorites: Bool = false, fixtureHome: Bool = false, fixturePlayerSettings: Bool = false, fixtureZone: DeskZone? = nil, fixtureActions: [RemoteAction] = [], fixtureZapList: Bool = false, fixtureAddSource: Bool = false, fixtureLists: Bool = false,
         fixturePlayer: Bool = false, fixtureHoldsControls: Bool = false, fixtureTracksPanel: Bool = false,
         fixtureBanner: Bool = false, fixtureUsesRealVideo: Bool = false, fixtureStudio: StudioShelf? = nil, fixtureStudioStart: String? = nil, fixtureLiveGuide: Bool = false) {
        self.nativeFocus = nativeFocus
        self.focusRelay = focusRelay
        self.fixtureActions = fixtureActions
        self.fixtureHoldsControls = fixtureHoldsControls
        #if os(macOS) || os(tvOS)
        _showingLiveGuide = State(initialValue: fixtureLiveGuide)
        if fixtureLiveGuide {
            let controller = ProgrammeGuideController()
            controller.active = true
            _guideController = State(initialValue: controller)
        }
        #endif
        if fixturePlayer {
            fixturePictureStandIn = !fixtureUsesRealVideo
            _page = State(initialValue: .player)
            _playerTracks = State(initialValue: fixtureTracksPanel)
        }
        _addingSource = State(initialValue: fixtureAddSource)
        if fixtureLists { _itemOptions = State(initialValue: fixtureSelection) }
        if fixtureZapList {
            self.fixtureZapList = true
            fixturePictureStandIn = true
            _page = State(initialValue: .player)
            _zapListVisible = State(initialValue: true)
            _zapKeyboard = State(initialValue: true)
            #if os(tvOS)
            _zapRemote = State(initialValue: ZapRemote(focusID: fixtureSelection?.id))
            #else
            _zapFocusID = State(initialValue: fixtureSelection?.id)
            #endif
        }
        if fixtureHome { _page = State(initialValue: .home) }
        if let fixtureZone {
            _zoneMode = State(initialValue: true)
            _zoneFocus = State(initialValue: fixtureZone)
        }
        if fixturePlayerSettings {
            _page = State(initialValue: .player)
            _playerSettings = State(initialValue: DeskSettingsRequest())
            fixturePictureStandIn = true
        }
        if let fixtureSettingsPage {
            _page = State(initialValue: .settings)
            _settingsRequest = State(initialValue: DeskSettingsRequest(page: fixtureSettingsPage))
        }
        #if os(macOS)
        if let fixtureStudio {
            _page = State(initialValue: .settings)
            _studioShelf = State(initialValue: fixtureStudio)
            self.fixtureStudioStart = fixtureStudioStart
        }
        #endif
        _favoritesMode = State(initialValue: fixtureFavorites)
        self.fixtureSearchSubmission = fixtureSearchSubmission
        self.fixtureSearchObservation = fixtureSearchObservation
        self.fixtureRestoreBrowsing = fixtureRestoreBrowsing
        _pendingBrowseRestore = State(initialValue: fixtureRestoreBrowsing)
        _showingSearch = State(initialValue: fixtureSearchSubmission != nil)
        #if os(macOS) || os(tvOS)
        // The desk lists countries and languages in its navigation column.
        _sidebarCountries = State(initialValue: fixtureOpenCountries)
        #else
        _showingCountries = State(initialValue: fixtureOpenCountries)
        #endif
        if fixtureBanner {
            // The bare picture just after a change of channel: its banner alone.
            fixturePictureStandIn = !fixtureUsesRealVideo
            _page = State(initialValue: .player)
            _cinemaControls = State(initialValue: false)
            #if os(macOS)
            _keyboardPointer = State(initialValue: NSEvent.mouseLocation)
            #endif
            _zapSurfing = State(initialValue: true)
            _zapBanner = State(initialValue: true)
        }
        var focus: String? = fixtureBanner ? "cinema-controls" : fixturePlayer ? "playpause" : fixtureSelection?.id ?? "tab-live"
        if let fixtureSelection, !fixtureSelection.isSeriesCollection, fixtureOpenItem {
            _heldItem = State(initialValue: fixtureSelection)
            _heldDetails = State(initialValue: fixtureSelection.details)
            _caseExpanded = State(initialValue: true)
        }
        if let fixtureSelection,fixtureSelection.isSeriesCollection,let first=fixtureSeasons.first {
            _series=State(initialValue:fixtureSelection)
            _seasons=State(initialValue:fixtureSeasons)
            _seasonNumber=State(initialValue:fixtureOpenSeason ?? first.number)
            // An episode that plays keeps the picture: its series is only
            // remembered under it, as when the episode was started from its
            // fiche, which Back shows again.
            if !fixturePlayer {
                _page=State(initialValue:.series)
                focus = "season-\(fixtureOpenSeason ?? first.number)"
                _heldItem=State(initialValue:fixtureSelection)
                _heldDetails=State(initialValue:fixtureSelection.details)
                _heldSeasonNumber=State(initialValue:fixtureOpenSeason ?? first.number)
                _heldEpisodeID=State(initialValue:fixtureEpisodeID)
                _caseExpanded=State(initialValue:true)
            }
        }
        _browse = State(initialValue: FluxBrowseSelection(focusID: focus, previewID: fixtureSelection?.id, previewItem: fixtureSelection))
    }
    #else
    init(nativeFocus: FocusState<String?>.Binding, focusRelay: FluxFocusRelay) {
        self.nativeFocus = nativeFocus
        self.focusRelay = focusRelay
    }
    #endif

    private var visibleSlice: CatalogSlice {
        // The search shows what its query finds over the whole kind, and
        // nothing before something is typed.
        if library.searchScreen {
            return searchQuery.isEmpty ? CatalogSlice() : library.catalogResults.slice(group: nil)
        }
        return continueOnly ? resumeSlice : library.catalogResults.slice(group:group)
    }
    private var searchQuery: String { library.search.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var catalogFocusContext: CatalogFocusRequest {
        CatalogFocusRequest(sourceID: library.selectedSourceID, kind: library.contentKind,
                            query: library.search, group: group,
                            presetID: library.selectedPresetID, resumeOnly: continueOnly,
                            countryCodes: library.countryCodes)
    }
    private var visible: CatalogItems { visibleSlice.items }
    private var groups: [String] { library.scopeGroups }
    /// The preview of the channels is folded away, and nothing plays behind it.
    /// The column of a section folds away. The search and the lists of
    /// favourites keep theirs: it is what they show.
    private var columnFoldable: Bool { usesDesk && !library.searchScreen && !favoritesMode }
    private var columnFolded: Bool { columnFoldable && deskFolds.isFolded(.column, in: library.contentKind) }
    private var displayedItems: CatalogItems { visible }
    private var catalogHorizontalSpan: Int? { catalogScrollAxis == .horizontal ? max(1, catalogHorizontalRows) : nil }
    private var catalogStripSpan: Int { catalogHorizontalSpan ?? max(1, columns) }
    private var catalogScrollAxes: Axis.Set { catalogScrollAxis == .vertical ? .vertical : .horizontal }
    /// The preview stays with the channel chosen last wherever the remote
    /// goes on the screen, as on a Mac: the list, the actions beside the
    /// picture, the column, the search field, the dock. "pourquoi l'apercu
    /// disparait si on va dans la zone" (David, 27/11), "on perd l'aperçu si
    /// on sort de la liste, c pas bon non plus" (28/11). Choosing a category,
    /// a list or a country, or typing a search, lets the channel go, and its
    /// preview with it.
    private var livePreviewAllowed: Bool {
        guard heldItem == nil, entranceItem == nil, !modalOpen, scenePhase == .active else { return false }
        #if os(macOS) || os(tvOS)
        if showsHome { return livePreviewTarget != nil && !deskCovered }
        #endif
        #if os(macOS)
        if usesDesk, (remoteNavigationActive ? focusID : hoveredCatalogItemID) != previewItem?.id { return false }
        #endif
        #if os(macOS) || os(tvOS)
        if showingLiveGuide && !library.searchScreen && !favoritesMode { return false }
        #endif
        return page == .catalogue && library.contentKind == .live
    }
    /// The channel whose picture plays in its tile: the one selected in the
    /// list, or on the shelf of the home screen.
    private var livePreviewTarget: IPTVItem? {
        #if os(macOS) || os(tvOS)
        if showsHome { return homeSelectedTile?.item.flatMap { $0.kind == .live ? $0 : nil } }
        #endif
        return previewItem
    }
    /// The films and the series have no such preview: their selection, which
    /// moves with every press, does not start its task again.
    private var livePreviewKey: String {
        let allowed = livePreviewAllowed
        let channel = allowed ? livePreviewTarget.flatMap { $0.kind == .live ? $0.id : nil } : nil
        return "\(allowed)|\(channel ?? "")|\(automaticLivePreview)|\(livePreviewDelay.rawValue)|\(library.selectedSourceID?.uuidString ?? "")"
    }
    private func revealCatalogItem(_ id: String) {
        guard visibleSlice.item(id: id) != nil else { return }
        // Older versions saved a page as well as a stable title ID. The ID
        // now determines restoration in either axis; paging no longer does.
        if library.catalogPage != 0 { library.catalogPage = 0 }
    }
    /// Brings a title of the catalogue into its frame, by whole strips: no
    /// further than it takes to see it, and the strip beyond it when the keys
    /// come from `previous`. `opening`: the catalogue opens on it, and shows
    /// what stands before and after it.
    private func scrollCatalog(to id: String, reader: ScrollViewProxy?, opening: Bool = false, from previous: String? = nil) {
        guard let reader else { return }
        guard page == .catalogue, let index = visibleSlice.index(of: id) else {
            // Looked for in the grid, a control beside the titles has every strip of
            // them built in turn, thousands of them, to end nowhere: at each press
            // down the column, and under a channel opened from it. What stands beside
            // the grid brings its own controls into view.
            guard !gridStands else {
                #if os(tvOS)
                if isDeskSidebarID(id) { centreColumn(on: id) }
                #endif
                return
            }
            reader.scrollTo(id, anchor: .center)
            return
        }
        let span = catalogStripSpan, vertical = catalogScrollAxis == .vertical
        let shown = max(1, vertical ? catalogHorizontalRows : columns)
        let strip = index / span
        if opening {
            #if os(tvOS)
            let place = scrolls.strips.anchor(strip: strip, shown: shown)
            #else
            let place = CGFloat(CatalogRowRest.anchor(row: strip, rows: shown))
            #endif
            reader.scrollTo(FluxCatalogStripID(number: strip, axis: catalogScrollAxis),
                            anchor: vertical ? UnitPoint(x: 0, y: place) : UnitPoint(x: place, y: 0))
        } else {
            let from = previous.flatMap { visibleSlice.index(of: $0) }.map { $0 / span }
            let revealed = CatalogRowRest.revealed(row: strip, from: from, rows: shown, count: 1 + (visible.count - 1) / span)
            #if os(tvOS)
            if scrolls.strips.reveal(revealed, shown: shown) { return }
            #endif
            reader.scrollTo(FluxCatalogStripID(number: revealed, axis: catalogScrollAxis), anchor: nil)
        }
    }
    /// The grid of the titles is on the screen, or waits under what was opened from it.
    private var gridStands: Bool {
        #if os(macOS) || os(tvOS)
        screens.holdsCatalogue
        #else
        page == .catalogue
        #endif
    }
    private func recenterCatalogSelection() {
        let selected = focusID == "catalog-axis" ? (previewID ?? catalogAxisReturnID) : (heldItem?.id ?? previewID ?? library.browseItemID)
        guard page == .catalogue, let item = visibleSlice.item(id: selected) else { return }
        let axis = catalogScrollAxis
        Task { @MainActor in
            await Task.yield()
            guard page == .catalogue, catalogScrollAxis == axis, visibleSlice.item(id: item.id) != nil else { return }
            scrollCatalog(to: item.id, reader: scrolls.pane, opening: true)
            if focusID == "catalog-axis" { systemFocus = "catalog-axis" }
        }
    }
    private func toggleCatalogAxis() {
        catalogAxisReturnID = visibleSlice.item(id: previewID ?? library.browseItemID)?.id ?? visible.first?.id
        catalogAxisChoice = catalogScrollAxis == .vertical ? .horizontal : .vertical
        focusID = "catalog-axis"
        systemFocus = "catalog-axis"
        recenterCatalogSelection()
    }
    private var catalogAxisButton: some View {
        navButton("Défilement du catalogue", icon: catalogScrollAxis == .vertical ? "arrow.up.arrow.down" : "arrow.left.arrow.right",
                  id: "catalog-axis", iconOnly: true, compact: usesDesk, action: toggleCatalogAxis)
            .accessibilityValue(Text(LocalizedStringKey(catalogScrollAxis.title)))
            .accessibilityHint("Changer le sens de défilement en conservant le titre sélectionné.")
            #if os(tvOS)
            .onMoveCommand { direction in
                if FluxRemoteKeys.shared.receiveMove(direction) { return }
                if direction == .down, let id = previewID ?? catalogAxisReturnID,
                   visibleSlice.item(id: id) != nil { handEdge(to: id) }
            }
            #endif
    }
    private func rebuildResumeSlice() {
        guard continueOnly else { resumeSlice = CatalogSlice(); return }
        let ids = Set(playback.history.entries.values.lazy.filter(\.resumable).map(\.id))
        resumeSlice = library.begun(ids, in: library.catalogResults.slice(group: group))
    }
    private func resetCatalogWindow() {
        rebuildResumeSlice(); library.catalogPage = 0; catalogAxisReturnID = nil
    }
    private func entersGridFromScope(_ id: String) -> Bool {
        columnFoldable && page == .catalogue && (id == "group-all" || id == "continue-only"
            || id.hasPrefix("live-category-") || id.hasPrefix("live-preset-"))
    }
    private func requestColumnGridEntry() {
        guard columnFoldable, !columnFolded, page == .catalogue, heldItem == nil else { return }
        #if os(macOS) || os(tvOS)
        if showingLiveGuide && library.contentKind == .live && !library.searchScreen && !favoritesMode {
            enterLiveGuideGrid()
            return
        }
        #endif
        searchFocus = false; liveGroupSearchFocus = false
        cancelBrowsingRestore()
        columnGridRequest = catalogFocusContext
        resolveColumnGridEntry()
    }
    private func resolveColumnGridEntry() {
        #if os(macOS) || os(tvOS)
        guard let request = columnGridRequest else { return }
        guard request == catalogFocusContext, page == .catalogue, heldItem == nil, !modalOpen else {
            columnGridRequest = nil
            return
        }
        guard !library.isLoading, !library.isFiltering else { return }
        Task { @MainActor in
            // Scope observers clear the old preview in this transaction.
            await Task.yield()
            guard columnGridRequest == request, request == catalogFocusContext,
                  page == .catalogue, heldItem == nil, !modalOpen,
                  !library.isLoading, !library.isFiltering else { return }
            columnGridRequest = nil
            rebuildResumeSlice()
            guard let item = visibleSlice.item(id: library.browseItemID ?? previewID) ?? visible.first else {
                // An empty scope keeps its categories reachable.
                if library.credentialIssue != nil, let source = library.selectedSource, source.kind != .m3uFile {
                    // A failed source has no grid to enter, but its visible
                    // recovery control must remain reachable from the column.
                    handDeskFocus(to: "reconnect-source")
                } else {
                    handDeskFocus(to: deskScopeID)
                }
                return
            }
            enterGridFromColumn(item)
        }
        #endif
    }
    /// The list is being asked of its provider: the home screen and the
    /// loading panel, and nothing else. A film or a channel that plays is
    /// never covered, and the form of a source shows the panel itself.
    private var loadingCovers: Bool {
        guard let running = library.synchronization, !running.inForm else { return false }
        return page != .player && entranceItem == nil && !addingSource && editingSource == nil
    }
    private var loadingPanel: some View {
        ListLoadingPanel(state: library.listLoading, cancel: { library.cancelLoading() })
            .transition(.opacity)
            .deskBoxed()
    }
    /// The screen that the panel covered takes the remote, or the keys, back.
    private func loadingMoved(covers: Bool) {
        #if os(macOS)
        library.listLoading.dropsRepeats = true
        guard !covers, page != .player else { return }
        if showsHome, focusID == nil { focusID = currentDockID }
        giveKeysBack()
        #elseif os(tvOS)
        guard !covers, !deskCovered else { return }
        // The settings give it back to the key that asked for the list.
        if page == .settings { settingsPagesRequest &+= 1; return }
        // A list that came gives back the title it remembers.
        if page == .catalogue, pendingBrowseRestore { return }
        if showsHome, focusID == nil { focusID = currentDockID }
        let id = focusID, token = caseToken
        Task { @MainActor in
            await Task.yield()
            guard caseToken == token, !deskCovered, focusID == id else { return }
            // The key of the catalogue says when it has the remote, too.
            if id == "reload" { holdRemote(on: "reload") { caseToken == token && !deskCovered && focusID == "reload" }; return }
            systemFocus = nil
            if let id { sendRemote(to: id) { caseToken == token && !deskCovered } }
        }
        #else
        guard covers else { return }
        showingSources = false; showingLists = false; showingGroups = false; showingCountries = false; showingNavigationMenu = false
        #endif
    }
    #if os(macOS)
    /// Has the keys of the window where no control of the screen can have
    /// them: under a message, which stands over controls that are out of
    /// reach, and in the settings, whose controls only show where the keys are.
    private static let windowKeysID = "window-keys"
    /// The loading panel had the keys of the window, and went with them:
    /// without a control that has them, none of the keys is heard.
    private func giveKeysBack() {
        let token = caseToken
        Task { @MainActor in
            var target: String?
            for attempt in 0..<12 {
                await Task.yield()
                guard caseToken == token, !loadingCovers, heldItem == nil, itemOptions == nil, !displayPanel, page != .player,
                      !searchFocus, !liveGroupSearchFocus else { return }
                // What does not answer, or is not there any more, leaves them to the window.
                let wanted = attempt < 10 && library.alertMessage == nil && page != .settings ? focusID : nil
                target = wanted ?? Self.windowKeysID
                if wanted == nil, !windowHoldsKeys { windowHoldsKeys = true; await Task.yield() }
                if systemFocus != target { systemFocus = target }
                try? await Task.sleep(nanoseconds: 60_000_000)
                if systemFocus == target { return }
            }
        }
    }
    #endif
    private var modalOpen: Bool { loadingCovers || panelOpen }
    private var panelOpen: Bool { playerSettings != nil || otherPanelOpen }
    // The settings over the picture have their own remote actions.
    private var remoteBlocked: Bool { loadingCovers || otherPanelOpen || (playerSettings != nil && page != .player) }
    private var otherPanelOpen: Bool {
        #if os(macOS) || os(tvOS)
        if programmeGuide != nil { return true }
        #else
        if mobileGuideChannel != nil { return true }
        #endif
        return personalSearchShown || library.personalPanelCount > 0 || resumeChoice != nil || addingSource || editingSource != nil || presetEditor != nil || deletingPreset != nil || itemOptions != nil || displayPanel || personalItem != nil || showingSources || showingLists || showingEngines || showingGroups || showingCountries || showingNavigationMenu || library.alertMessage != nil || studioOpen
    }
    private var studioOpen: Bool {
        #if os(macOS)
        studioShelf != nil
        #else
        false
        #endif
    }
    private var handlesCatalogueBack: Bool {
        guard page == .catalogue, let id = focusID else { return false }
        return !id.hasPrefix("tab-") && id != "search"
    }
    /// The width that a cell of the catalogue aims at, before its frame says
    /// how many stand whole.
    private var cardWidth: CGFloat {
        return Desk.tv(CGFloat(catalogLook.aim(compact: density == "compact")))
    }
    /// The measures of the films and the series in their catalogue.
    private var catalogCells: CatalogCells {
        #if os(tvOS)
        CatalogCells(look: catalogLook, spacing: catalogSpacing, compact: density == "compact", scale: Double(Desk.tv(1)), lean: true, caption: deskNameRoom)
        #else
        CatalogCells(look: catalogLook, spacing: catalogSpacing, compact: density == "compact", scale: Double(Desk.tv(1)), lean: false, caption: deskNameRoom)
        #endif
    }
    /// The room of the name under a sleeve of the desk, when it is asked for
    /// there: two lines of it, at the size the settings give the texts, and
    /// the space above them.
    private var deskNameRoom: Double {
        sleeveNames == .shown ? Double(Desk.tv(70) * DeskTextScale.shared.value) : 0
    }
    private var showingAllCatalog: Bool {
        CatalogScope.isAll(group:group,search:library.search,presetID:library.selectedPresetID,resumeOnly:continueOnly)
    }
    private func showAllCatalog() {
        continueOnly=false;group=nil;library.selectedPresetID=nil;library.search=""
        groupSearch = ""
        clearPreview();resetCatalogWindow();focusID = library.contentKind == .live && !televisionLayout && !liveSidebarVisible ? "categories" : "group-all"
    }
    private func toggleResumeFilter() {
        if !continueOnly {library.selectedPresetID=nil}
        continueOnly.toggle()
    }
    private func toggleQuickFavorites() {
        continueOnly=false
        library.selectedPresetID = library.selectedPresetID == FavoritePresets.defaultID(for:library.contentKind) ? nil : FavoritePresets.defaultID(for:library.contentKind)
    }
    private var headerSpacing: CGFloat {
        #if os(tvOS)
        return 25
        #else
        return 12
        #endif
    }

    #if os(tvOS)
    /// Once per launch, after the first screen is placed: the two hidden
    /// fiches mount when the remote has fallen quiet for a second and a half
    /// — the `lastRemoteServed` of P3 — and unmount two seconds after their
    /// mount. A fiche that opens before the mount cancels it: its opening
    /// instantiates the types anyway, and the work would be paid twice.
    private func armP8Preheat() {
        guard Self.p8Prechauffe, !p8PreheatArmed else { return }
        p8PreheatArmed = true
        Task { @MainActor in
            while library.remoteRested < 1.5 {
                try? await Task.sleep(nanoseconds: 250_000_000)
                guard !Task.isCancelled else { return }
                if heldItem != nil { p8PreheatDone = true; return }
            }
            guard heldItem == nil else { p8PreheatDone = true; return }
            p8PreheatMounted = true
            try? await Task.sleep(nanoseconds: 2_000_000_000)
            p8PreheatDone = true
        }
    }

    /// The two hidden fiches of P8: a film and a series, mounted once at rest,
    /// invisible to the remote, to the focus and to accessibility — disabled,
    /// not focusable, no hit testing, hidden, out of every focus section —
    /// with no picture loaded and nothing asked of the network: their dummy
    /// titles carry no address, and their side effects are off (seasons,
    /// trailer, focus).
    @ViewBuilder
    private var p8FichePreheat: some View {
        if Self.p8Prechauffe, p8PreheatMounted, !p8PreheatDone {
            ZStack {
                p8PreheatFiche(id: "p8-prechauffe-film", name: "P8 préchauffe film", kind: .movie, series: false)
                p8PreheatFiche(id: "p8-prechauffe-serie", name: "P8 préchauffe série", kind: .series, series: true)
            }
            .frame(width: 1, height: 1)
            // Hidden at the view level, not only at the accessibility level:
            // the fiches declare their own accessibility containers inside,
            // and a hidden ancestor alone does not keep them out of the tree
            // (the bench of 11/12 found the two mounts in it). Hidden still
            // lays the fiches out, so their types are instantiated at rest.
            .hidden()
            .disabled(true)
            .focusable(false)
            .allowsHitTesting(false)
            .accessibilityElement(children: .ignore)
            .accessibilityHidden(true)
        }
    }

    /// One hidden fiche of P8: a dummy title with no picture and no address,
    /// side effects off, so that only its types are instantiated.
    private func p8PreheatFiche(id: String, name: String, kind: IPTVMediaKind, series: Bool) -> some View {
        MediaDetailPresentation(item: IPTVItem(id: id, sourceID: Self.p8PreheatSource, name: name, group: "",
                                               logoURL: nil, kind: kind, directURL: nil, xtreamStreamID: nil,
                                               fileExtension: nil, isSeriesCollection: series),
                                details: IPTVDetails(), close: {}, play: {}, playEpisode: { _, _ in },
                                favorite: { _ in }, quickFavorite: {}, isFavorite: false, remoteEvent: nil,
                                preheating: true)
    }
    #endif

    var body: some View {
        let _ = FluxProbe.hit("screen")
        // The selection is drawn from here, except after a quiet move.
        let _ = selectionEpoch
        // And its texts in the language of the interface.
        let _ = InterfaceLanguage.current
        let _ = connectFocus()
        activeCatalogue
            // Read here once for every tile and every panel of the screens.
            .environment(\.fluxRichGlass, richGlass)
            .environment(\.fluxRichMotion, focusMotion)
            .environment(\.fluxArtwork, artworkEnabled)
            .environment(\.fluxWindowLook, windowLook)
            .environment(\.fluxScreenAccent, themeAccent)
            // A name that turns bold or dim under the remote is drawn once:
            // the animation of its tile had every step between its two
            // faces drawn as a text of its own.
            .contentTransition(.identity)
            #if os(tvOS)
            // P8: the hidden fiches mount once, behind the screen, when the
            // remote falls quiet — out of every focus section, and never when
            // a fiche opened first.
            .background(alignment: .topLeading) { p8FichePreheat }
            .onAppear { armP8Preheat() }
            #endif
    }

    // Opaque subview boundaries keep each SwiftUI expression small enough for
    // all four Apple SDK builds without erasing view identity or adding layers.
    private var catalogueLayout: some View {
        GeometryReader { geometry in
            responsiveBrowser(geometry: geometry)
        }
        #if os(macOS)
        // The margins of the desk around its picture: what fills the
        // screen of a television fills the window here, and the rest keeps inside.
        .safeAreaPadding(Desk.screenMargins)
        #elseif os(tvOS)
        // The desk keeps its own margins instead of the wide ones of the
        // system, for UIKit as for SwiftUI; what ignores the safe area (the
        // picture of a title, the backdrops, the video) still fills the
        // whole screen.
        .background(FluxTelevisionMargins(margins: Desk.screenMargins).frame(width: 0, height: 0).accessibilityHidden(true))
        #endif
    }

    private func browserPane(reader: ScrollViewProxy) -> some View {
        ZStack {
            #if os(macOS) || os(tvOS)
            deskPane(reader: reader)
            #else
            touchPane(reader: reader)
                .opacity(loadingCovers ? 0 : 1)
                .allowsHitTesting(!loadingCovers)
                .accessibilityHidden(loadingCovers)
            if loadingCovers { loadingPanel }
            #endif
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .coordinateSpace(name: "club-pane")
        .onChange(of: loadingCovers) { _, covers in loadingMoved(covers: covers) }
    }


    private func focusedBrowserPane(reader: ScrollViewProxy) -> some View {
        scrolls.pane = reader
        return browserPane(reader: reader)
        .onChange(of: page) { previous, destination in
            // The pictures of the next rows no longer wait for anyone, and a
            // stream may be opening.
            if destination != .catalogue { ArtworkAhead.stop() }
            // A query on a home tile is submitted as the catalogue opens.
            if destination != .catalogue { pendingCatalogFocus = nil }
            shortcutDockVisible = false
            if destination == .catalogue, pendingBrowseRestore { restoreBrowsingContext(); return }
            guard previous == .series,destination == .catalogue,let target=focusID,visibleSlice.item(id:target) != nil else{return}
            revealCatalogItem(target)
            Task { @MainActor in
                await Task.yield()
                guard page == .catalogue,heldItem == nil,focusID == target else{return}
                sendRemote(to: target, reader: reader) { page == .catalogue && heldItem == nil }
            }
        }
        .onChange(of: heldItem?.id) { _, id in
            if id != nil { pendingCatalogFocus = nil }
            if id == nil, page == .catalogue, pendingBrowseRestore { restoreBrowsingContext(); return }
            #if os(tvOS)
            let returnTarget = deskReturnTarget ?? focusID
            #else
            let returnTarget = focusID
            #endif
            guard id == nil, page != .player, let target=returnTarget else{return}
            if page == .catalogue {revealCatalogItem(target)}
            let token = caseToken
            Task { @MainActor in
                await Task.yield()
                guard caseToken == token, heldItem == nil, page != .player, !searchFocus else{return}
                #if os(tvOS)
                guard (deskReturnTarget ?? focusID) == target else { return }
                #endif
                sendRemote(to: target, reader: reader) { caseToken == token && heldItem == nil && page != .player && !searchFocus }
            }
        }
        .onChange(of: focusChange) { _, change in
            // A quiet move has done all this already, and the focus it left
            // is the one this move comes from.
            let previous = browse.handledFocusID
            browse.handledFocusID = change.id
            guard change.id != previous else { return }
            #if FLUX_CATALOG_UI_TESTING
            reportSearchFocusFixture()
            #endif
            guard let id = change.id, heldItem == nil else { return }
            if visibleSlice.item(id: id) != nil, shortcutDockVisible {
                shortcutDockVisible = false; catalogDockReturnID = nil
            }
            // Native focus may move while a saved source is still loading.
            // Highlight that control without replacing the saved page/item;
            // restoration reveals and previews its own destination below.
            if page == .catalogue, !pendingBrowseRestore, let item = visibleSlice.item(id:id) {
                revealCatalogItem(id); setPreview(item)
            }
            #if os(tvOS)
            // The search field owns a separate Boolean focus binding.
            if id == DeskZone.searchID { return }
            // Scroll lazy destinations into existence without mistaking an
            // early programmatic binding write for native focus readiness.
            if !pendingBrowseRestore || page != .catalogue { systemFocus = id }
            // Where the remote already is, the system has brought the list
            // along by whole strips (`fluxRestsOnStrips`): asking it again
            // would lay the whole grid out and cut its movement short.
            if FluxFocusLedger.shared.real != id || visibleSlice.item(id: id) == nil { scrollCatalog(to: id, reader: reader) }
            #else
            if remoteNavigationActive && !searchFocus && !liveGroupSearchFocus {
                systemFocus = id
                scrollCatalog(to: id, reader: reader, from: previous)
            }
            #endif
        }
        .onChange(of: catalogScrollAxis) { _, _ in recenterCatalogSelection() }
        .onChange(of: catalogOrder) { _, _ in library.reorderCatalog() }
        .onChange(of: catalogGrouping) { _, _ in library.regroupCatalog() }
        .onChange(of: catalogGroupOrder) { _, _ in library.reorderCategories() }
        .onChange(of: catalogHorizontalRows) { _, _ in recenterCatalogSelection() }
        #if os(tvOS)
        .onChange(of: searchFocus) { _, focused in
            if focused, page == .catalogue, heldItem == nil, !modalOpen {
                // A handoff in flight owns the remote: while a held title
                // is being given back, the system may rest a moment on the
                // search above the grid. Let the hold finish instead of
                // crossing to the axis or to the field.
                if remoteHold == DeskZone.searchID { return }
                if remoteHold != nil {
                    searchFocus = false
                    return
                }
                // Search spans the columns above the grid. At the top of
                // the visible scroll area UIKit can jump there even when a
                // previous catalogue row still exists above the viewport.
                if !voiceOverEnabled, !FluxPointerState.shared.active, !pendingBrowseRestore,
                   FluxPointerState.shared.lastFocusHeading.contains(.up),
                   let id = focusID, visibleSlice.item(id: id) != nil,
                   let target = deskContentMove(from: id, .up), target != id,
                   target == "catalog-axis" || visibleSlice.item(id: target) != nil {
                    searchFocus = false
                    handEdge(to: target)
                    return
                }
                browserHasEnteredFocus = true
                resolveBrowseRestoreFocus()
            }
        }
        .onChange(of: liveGroupSearchFocus) { _, focused in
            // The filter of the categories is the control nearest to the top
            // of the catalogue: it is reached from the column, not from a title.
            if focused, deskReturnTarget == nil, remoteHold == nil,
               !pendingBrowseRestore, page == .catalogue, heldItem == nil, !modalOpen,
               !FluxPointerState.shared.active, visibleSlice.item(id: focusID) != nil { enterColumn() }
        }
        #endif
    }
    /// The focus of the system has moved: the window says so. The screen
    /// is not rebuilt for the move itself, only for what it changes here.
    private func nativeFocusMoved(to id: String?) {
        #if os(macOS)
        // The selection is where it was: the window only hears the keys.
        if id == Self.windowKeysID { return }
        if let requested = pendingFanRow {
            // AppKit can still report the icon while its new row is mounting.
            // A deliberate arrow to the icon has already changed focusID.
            if dockFan != nil, remoteNavigationActive, !voiceOverEnabled,
               focusID == requested, id != requested { return }
            pendingFanRow = nil
        }
        if id != nil, windowHoldsKeys { windowHoldsKeys = false }
        #endif
        #if os(tvOS)
        // Every move the screen sees counts: the quiet beat of the channel
        // list only lands while no newer move has come (0.9.58, the gate).
        focusMovesSeen = focusMovesSeen &+ 1
        // The banner of the episodes is entered on what it shows, whatever
        // the remote came from, and moving along its seasons shows each
        // one's episodes at once (R3). Its rules read the move the relay
        // heard, in order, and never a stale one.
        if page == .player, zapListVisible, zapEpisodes, bannerFocusMoved(to: id) { return }
        if page == .player, zapListVisible, heldItem == nil, let id, id.hasPrefix("zap-"), id != "zap-list" {
            moveQuietly(toRow: id, of: nil)
            // A list that the system brings along by the least shows what follows.
            (id.hasPrefix("zap-season-") ? scrolls.seasons : scrolls.channels)?.scrollTo(id, anchor: .center)
            return
        }
        if let destination = deskReturnTarget, heldItem == nil, !pendingBrowseRestore {
            // Removing the fiche remounts its dock as well as its catalogue.
            // Keep the intended poster while UIKit settles on a dock icon.
            guard id == destination else { return }
            if FluxFocusLedger.shared.real == destination { deskReturnTarget = nil }
        }
        // The remote found a strip at an edge: nothing else lay that way.
        if let id, let side = DeskEdges.Side(id: id) { crossEdge(side); return }
        deskEdges.moved(to: id)
        #endif
        if page == .player, playerControlsVisible, id != nil, id != "cinema-controls" { revealPlayerControls() }
        #if os(tvOS)
        // A control of the player is being handed the remote: where the
        // system rests meanwhile is not a move of the user. Once a title of
        // the catalogue has it, an arrow that leaves it is one: the press that
        // came right after was taken back, and lost.
        if let held = remoteHold {
            if id == held { remoteHoldReached = remoteHasReached(held) }
            else if remoteHoldReached, !FluxPointerState.shared.lastFocusHeading.isEmpty { releaseRemoteHold(held) }
            else { return }
        }
        if let id, id == focusID, id == currentDockID { restoreHeldTitle() }
        // The remote left the open folder for another icon: it closes.
        // Only where the focus of the system is the remote itself: on a
        // Mac the keys and the pointer close it, and the focus of the
        // window, which follows them, may still be on its way.
        if let fan = dockFan, let id, id != fan, !id.hasPrefix(DockEntry.fanPrefix) { dockFan = nil }
        // A part of the home screen is entered where the remote left it: the
        // shelf on its tile, the bar on the icon of that shelf.
        if showsHome, !deskCovered, !modalOpen, !FluxPointerState.shared.active, let id, let from = focusID, id != from,
           homePart(of: id) != homePart(of: from), let wanted = homeEntry(of: homePart(of: id), from: from), wanted != id {
            handEdge(to: wanted)
            return
        }
        // The navigation column is entered on the row of what is shown,
        // whatever stands at the height the remote came from.
        // Not while the catalogue hands the remote back to a title: the
        // system may then rest a moment on a control of the column.
        // Not under the pointer: it presses what it rests on.
        if let id, deskReturnTarget == nil, !pendingBrowseRestore,
           page == .catalogue, heldItem == nil, !modalOpen,
           !FluxPointerState.shared.active,
           isDeskSidebarID(id), id != deskScopeID, visibleSlice.item(id: focusID) != nil {
            // The system looked for a neighbour sideways and found the
            // column while the remote walked the catalogue: the card still
            // has a neighbour that way, the walk continues on it, not on
            // the column. At the edge of the table there is none, and the
            // column is entered as before.
            let heading = FluxPointerState.shared.lastFocusHeading
            let way: RemoteAction? = heading.contains(.left) ? .left : heading.contains(.right) ? .right : nil
            if let from = focusID, let index = visibleSlice.index(of: from), let way,
               let next = RemoteNavigation.gridNeighbour(index: index, count: visible.count,
                   columns: columns, horizontalRows: catalogHorizontalSpan, action: way),
               next != index, next >= 0, next < visible.count {
                handEdge(to: visible[next].id)
                return
            }
            enterColumn()
            return
        }
        if let id, focusID == "catalog-axis", FluxPointerState.shared.lastFocusHeading.contains(.down),
           let kept = previewID ?? catalogAxisReturnID, id != kept, visibleSlice.item(id: id) != nil,
           visibleSlice.item(id: kept) != nil {
            handEdge(to: kept)
            return
        }
        // And the catalogue is entered from the column on the title that
        // was left there, not on the one that faces the row of the column.
        if let id, !pendingBrowseRestore, page == .catalogue, heldItem == nil, !modalOpen,
           !FluxPointerState.shared.active,
           let from = focusID, isDeskSidebarID(from), visibleSlice.item(id: id) != nil,
           let kept = library.browseItemID ?? previewID, kept != id, visibleSlice.item(id: kept) != nil {
            library.browseItemID = kept
            restoreBrowsingContext()
            return
        }
        // A lazy strip may not have mounted the neighbour yet. Keep a
        // directional move inside the catalogue whenever that neighbour
        // exists, instead of jumping to the dock at the viewport edge.
        if let id, page == .catalogue, heldItem == nil, !modalOpen, !voiceOverEnabled,
           FluxPointerState.shared.movesSelection, let index = visibleSlice.index(of: focusID),
           catalogDockReturnID == nil, visibleSlice.item(id: id) == nil {
            let heading = FluxPointerState.shared.lastFocusHeading
            let action: RemoteAction? = heading.contains(.down) ? .down : heading.contains(.up) ? .up
                : heading.contains(.right) ? .right : heading.contains(.left) ? .left : nil
            if let action, let next = RemoteNavigation.gridNeighbour(index: index, count: visible.count,
                    columns: columns, horizontalRows: catalogHorizontalSpan, action: action), next != index {
                handEdge(to: visible[next].id)
                return
            }
        }
        if id != nil, page == .catalogue, heldItem == nil, !modalOpen {
            browserHasEnteredFocus = true
        }
        if pendingBrowseRestore, pendingBrowseFocus != nil,
           page == .catalogue, heldItem == nil, !modalOpen {
            resolveBrowseRestoreFocus()
            // The incoming ID may be a temporary header. Do not let it
            // overwrite the destination that was just handed off.
            return
        }
        // Waiting for source data alone must not freeze the drawn focus:
        // there may never be a handoff if loading ends in an error.
        #endif
        #if !os(tvOS)
        // Removing the old results can make the native focus engine pick
        // the first header button before our submitted-search destination
        // is mounted. Keep that temporary fallback from cancelling the
        // explicit handoff; acknowledge only the requested destination.
        if let request = pendingCatalogFocus, request == catalogFocusContext,
           !library.isFiltering, page == .catalogue, heldItem == nil,
           !modalOpen, !searchFocus, !liveGroupSearchFocus {
            let target = visible.first?.id ?? emptyCatalogFocus
            guard id == target || focusID != target else { return }
            pendingCatalogFocus = nil
            #if FLUX_CATALOG_UI_TESTING
            reportSearchFocusFixture()
            #endif
        }
        #endif
        if heldItem == nil, let id, focusID != id {
            #if os(tvOS)
            // A move of the remote is one update of the screen: what follows
            // the selection is set with it, not after it.
            if page == .catalogue, !pendingBrowseRestore, let item = visibleSlice.item(id: id) {
                if movesQuietly(to: id) { FluxProbe.hit("move-quiet"); moveQuietly(to: item) }
                else { FluxProbe.hit("move-loud"); revealCatalogItem(id); setPreview(item); focusID = id }
            } else if showsHome, let tile = HomeTileFocus(id), let from = focusID, from == browse.handledFocusID,
                      HomeTileFocus(from)?.place == tile.place {
                FluxProbe.hit("move-quiet")
                moveQuietlyAtHome(to: tile)
            } else if let part = partOfMove(to: id) {
                FluxProbe.hit("move-quiet")
                moveQuietly(toRow: id, of: part)
            } else { focusID = id }
            #else
            focusID = id
            #endif
        }
        #if FLUX_CATALOG_UI_TESTING
        reportSearchFocusFixture()
        #endif
    }
    #if os(tvOS)
    /// The quiet beat of the channel list: a rest waits it alone before the
    /// list is recollapsed, and any newer move cancels it (0.9.58, the gate).
    @State private var catalogueSettleBeat: Task<Void, Never>?
    /// How many moves the screen has seen: the beat of a rest only lands
    /// while no newer move has come.
    @State private var focusMovesSeen: UInt = 0
    /// A native focus animation may leave its list between two strips
    /// (measured 0.9.58: an interruption of 280→9 pt inside a focus
    /// animation, then a rest settled off the strips, a row cut by 27 pt).
    /// The end of a directional move checks the rest here: it corrects only
    /// a rest that cuts the card the remote stands on, without rebuilding
    /// the screen, without writing the selection epoch. A rest that stands
    /// the card whole is left to the engine — correcting those measured
    /// dearer than they cost on the channel list (0.9.58).
    /// On the channel list a mid-walk recollage interrupts the quiet engine
    /// of the page (+7.7 % instructions measured, 0.9.58): there the rest
    /// waits a quiet beat, cancelled by any newer move. On a film or a
    /// series page the immediate correction is the gain (−21 % on the walk
    /// of the large catalogue), kept as it was measured.
    private func settleCatalogueStrips() {
        guard page == .catalogue, heldItem == nil, !deskCovered, !modalOpen,
              remoteHold == nil, !searchFocus, !liveGroupSearchFocus,
              !voiceOverEnabled, let id = FluxFocusLedger.shared.real,
              id == focusID, let index = visibleSlice.index(of: id) else { return }
        let strip = index / catalogStripSpan
        guard !scrolls.strips.standsWhole(strip) else { return }
        guard visibleSlice.item(id: id)?.kind == .live else {
            recollCatalogue(strip: strip)
            return
        }
        catalogueSettleBeat?.cancel()
        let seen = focusMovesSeen
        catalogueSettleBeat = Task { @MainActor in
            try? await Task.sleep(nanoseconds: 400_000_000)
            guard !Task.isCancelled, focusMovesSeen == seen else { return }
            catalogueSettleBeat = nil
            recollCatalogueSettled(id: id)
        }
    }
    /// The recollage of a settled rest: the guards of the screen are read
    /// again, once the quiet beat has passed alone.
    private func recollCatalogueSettled(id: String) {
        guard page == .catalogue, heldItem == nil, !deskCovered, !modalOpen,
              remoteHold == nil, !searchFocus, !liveGroupSearchFocus,
              !voiceOverEnabled, FluxFocusLedger.shared.real == id,
              id == focusID, let index = visibleSlice.index(of: id) else { return }
        let strip = index / catalogStripSpan
        guard !scrolls.strips.standsWhole(strip) else { return }
        recollCatalogue(strip: strip)
    }
    private func recollCatalogue(strip: Int) {
        let shown = max(1, catalogScrollAxis == .vertical ? catalogHorizontalRows : columns)
        _ = scrolls.strips.reveal(strip, shown: shown, animated: false)
    }
    #endif

    /// Stands a row of the column in the middle of its list, at once: behind the
    /// animation of the system, the list was laid out again at each of its pictures.
    /// A lazy list knows a category or a country by what its row stands for; asked for
    /// the name given to the row, it builds every one before it, or finds none.
    private func centreColumn(on id: String) {
        // A folded column has no list, and these keys stand above it.
        guard !columnFolded, !["countries", "countries-back", "countries-find"].contains(id) else { return }
        let prefix = ["live-category-", "country-"].first { id.hasPrefix($0) && id != "country-all" }
        scrolls.column?.scrollTo(prefix.map { String(id.dropFirst($0.count)) } ?? id, anchor: .center)
    }
    #if os(tvOS)
    /// Whether a move of the remote to this title can leave the screen as
    /// it is: it comes from another title of the page shown, on that page,
    /// and the handlers of a move have seen where it comes from.
    private func movesQuietly(to id: String) -> Bool {
        guard let from = focusID, from == browse.handledFocusID else { return false }
        return visibleSlice.item(id: from) != nil && visibleSlice.item(id: id) != nil
    }

    /// A move of the remote from one title to another of the page shown.
    /// The screen is not rebuilt for it: the list shows the focus itself, and
    /// the views that show the selection read it (`FluxBrowseReader`). What
    /// the handlers of a move do (`focusedBrowserPane`, `deskPane`) is done
    /// here, and the list follows at once. Down through a long list cost the
    /// whole screen at every row: two fifths of the work of a press, measured.
    private func moveQuietly(to item: IPTVItem) {
        let id = item.id
        if !library.isLoading && !library.isFiltering, library.browseItemID != id { library.browseItemID = id }
        if browse.previewID != id {
            if item.kind == .live { livePreview.stop() }
            browse.previewID = id
            browse.previewItem = item
        }
        browse.focusID = id
        browse.handledFocusID = id
        browse.movedQuietly()
        browse.changed()
        // The system brings the list along, by whole strips (`fluxRestsOnStrips`).
        if systemFocus != id { systemFocus = id }
        let part = deskZone(of: id)
        if litPart != part { litPart = part }
        FluxPointerTargets.shared.focusedID = id
        #if FLUX_CATALOG_UI_TESTING
        FluxPointerState.shared.benchFocus = id
        #endif
    }
    /// The part of the screen that a move stays in, when nothing else follows it there: the
    /// column, from one row to another, or the bar beside a section, from one icon to another.
    /// On the home screen, the shelves follow the bar.
    private func partOfMove(to id: String) -> DeskZone? {
        guard !showsHome, dockFan == nil, !pendingBrowseRestore,
              let from = focusID, from == browse.handledFocusID else { return nil }
        if isDeskSidebarID(from) && isDeskSidebarID(id) { return .column }
        return [from, id].allSatisfy { FluxDockItem(focusID: $0) != nil || DockEntry.isShelfID($0) } ? .dock : nil
    }
    /// A move of the remote among controls that show the focus themselves, of the column,
    /// of the bar or of the list over the picture: nothing else of the screen follows it.
    /// What the handlers of a move do is done here, as for a move within the catalogue.
    private func moveQuietly(toRow id: String, of part: DeskZone?) {
        browse.focusID = id
        browse.handledFocusID = id
        browse.movedQuietly()
        browse.changed()
        if systemFocus != id { systemFocus = id }
        if litPart != part { litPart = part }
        if part == .column { centreColumn(on: id) }
        FluxPointerTargets.shared.focusedID = id
        #if FLUX_CATALOG_UI_TESTING
        FluxPointerState.shared.benchFocus = id
        #endif
    }
    /// Gives the remote to the row of the column that stands for what is
    /// shown. That row may be far down a list that builds its rows as they
    /// come on screen: the column is brought to it, and it is asked again
    /// until it says it has the remote.
    private func enterColumn(on wanted: String? = nil) {
        columnGridRequest = nil
        let requested = wanted ?? deskScopeID
        guard let id = isDeskSidebarID(requested) ? requested : deskSidebarIDs.first else { return }
        let kind = library.contentKind, countries = sidebarCountries
        liveGroupSearchFocus = false
        focusID = id
        holdRemote(on: id, inColumn: true) {
            page == .catalogue && !deskCovered && !modalOpen && !guideController.active
                && focusID == id && library.contentKind == kind && sidebarCountries == countries
        }
    }

    /// Whether the strips at the edges stand around the screen: wherever the
    /// remote walks the screen and its bar, not over a fiche, a panel, the
    /// compass of the zones, an open folder or the picture. Not with
    /// VoiceOver, which reads what has the focus.
    private var edgesActive: Bool {
        !voiceOverEnabled && !deskCovered && !modalOpen && !zoneMode && dockFan == nil && page != .player
            && !(showingLiveGuide && library.contentKind == .live && !library.searchScreen && !favoritesMode && guideController.active)
    }

    /// The edges that lead somewhere: around the bar of the home screen, its
    /// two ends; with the bar, every side; without it, the right side, which
    /// comes round to the left of the screen.
    private var edgeSides: [DeskEdges.Side] {
        showsHome ? [.left, .right] : dockVisible ? DeskEdges.Side.allCases : [.right]
    }

    /// The remote reached a strip at an edge of the screen. It goes where a
    /// fresh press of a Mac goes from the control it left (`deskMove`). A
    /// control with a focus of its own, as the field of the search or a row
    /// of the settings, is not known here: from it Left goes to Back, and
    /// any other way to the icon of the screen.
    private func crossEdge(_ side: DeskEdges.Side) {
        let previous = deskEdges.last
        // The next crossing waits for another pause.
        deskEdges.moved(to: previous)
        let action = side.action
        let bar = dockVisible ? dockEntryIDs() : []
        // From the bar away from the screen, the settings take the remote on
        // the row of their page, as the keys of a Mac enter them.
        if page == .settings, let previous, bar.contains(previous), action == dockPosition.outward {
            settingsPagesRequest &+= 1
            return
        }
        let target: String?
        if let previous {
            if focusID != previous { focusID = previous }
            target = deskMove(action, fresh: true)
        } else {
            target = FluxDockNavigation.beyond(nil, action: action, position: dockPosition, dockIDs: bar,
                                               preferredDockID: currentDockID, backID: nil, topID: nil)
        }
        // "au lieu d'aller dans la barre dock, on repart à gauche à même
        // hauteur" (David, 27/11): Right past the right edge comes round to
        // the left of the screen, unless the screen leads on itself, as the
        // end of a row of titles to the next row; a bar on the right keeps it.
        if action == .right, !showsHome, !(dockVisible && dockPosition == .trailing),
           !(previous.map(bar.contains) ?? false), target.map({ $0 == previous || bar.contains($0) }) ?? true,
           let from = FluxPointerState.shared.lastFocusFrame {
            let shown = page
            FluxPointerState.shared.whenFramesAreKnown {
                guard page == shown, !deskCovered else { return }
                if !wrapAround(from: from) { leaveEdge(from: previous, to: target) }
            }
            return
        }
        leaveEdge(from: previous, to: target)
    }
    private func leaveEdge(from previous: String?, to target: String?) {
        guard let target, target != previous else {
            // Nowhere to go: the remote returns where it was.
            systemFocus = previous ?? currentDockID
            return
        }
        handEdge(to: target)
    }

    /// Gives the remote to the control furthest left at the height of the
    /// one it left (`DeskWrap`): a row of the column, a title, a key of the
    /// screen. Whether there was one.
    private func wrapAround(from: CGRect) -> Bool {
        guard let pointerLayer else { return false }
        let bar = Set(dockEntryIDs())
        let places = FluxPointerTargets.shared.targets(in: pointerLayer).filter {
            !bar.contains($0.id) && !$0.id.hasPrefix(DockEntry.fanPrefix) && DeskEdges.Side(id: $0.id) == nil
        }
        guard let id = DeskWrap.leftmost(atHeightOf: from, among: places.map { ($0.id, $0.frame) }),
              let place = places.first(where: { $0.id == id }) else { return false }
        if page == .catalogue, isDeskSidebarID(id) {
            enterColumn(on: id)
        } else if visibleSlice.item(id: id) != nil || focusRows.contains(where: { $0.contains(id) }) {
            handEdge(to: id)
        } else {
            place.focus(false)
        }
        return true
    }

    /// Above the search field the catalogue wraps to its Dock icon. UIKit can otherwise
    /// wrap to a channel in the first row before reaching the edge of the screen.
    private func leaveCatalogueSearchUp() -> Bool {
        guard searchFocus, page == .catalogue, dockVisible, dockPosition == .bottom,
              !voiceOverEnabled, !modalOpen else { return false }
        Task { @MainActor in
            guard searchFocus, page == .catalogue, dockVisible, !modalOpen else { return }
            searchFocus = false
            handEdge(to: currentDockID)
        }
        return true
    }

    /// Hands the remote to where a crossing leads.
    private func handEdge(to target: String) {
        if target == DeskZone.searchID { focusSearchField(); return }
        if page == .catalogue, isDeskSidebarID(target) { enterColumn(on: target); return }
        escapeOrigin = focusID
        focusID = target
        let shown = page
        sendRemote(to: target, reader: visibleSlice.item(id: target) != nil ? scrolls.pane : nil) {
            page == shown && !deskCovered && focusID == target
        }
    }
    #endif

    private func browserChrome(width: CGFloat) -> some View {
        HStack(spacing: 0) {
            ScrollViewReader { reader in
                focusedBrowserPane(reader: reader)
            }
            #if !os(tvOS)
            // The simulator is a real side panel, never covers catalogue/video.
            // On narrow mobile displays it is presented separately.
            if showRemote && page != .player && !cinema && !loadingCovers && width >= 800 {
                Divider().overlay(.white.opacity(0.08))
                remotePanel.fluxWindow(radius: 24).padding(12)
            }
            #endif
        }
        .background { background }
        .overlay {
            if let entranceItem {
                PlaybackEntranceView(kind: entranceItem.kind, expanded: entranceExpanded)
            }
        }
        .overlay(alignment: .top) {
            if let favoriteFeedback {
                Label(favoriteFeedback, systemImage: "checkmark.circle.fill")
                    .font(.callout.weight(.semibold)).padding(14)
                    .fluxWindow(radius: 18)
                    #if os(macOS)
                    .foregroundStyle(Color.white)
                    .environment(\.colorScheme, .dark)
                    #endif
                    .padding(.top, 18)
                    .allowsHitTesting(false).transition(.opacity)
            }
        }
        .allowsHitTesting(entranceItem == nil)
    }

    private func prepareBrowser(geometry: GeometryProxy) {
        playback.historyIDForItem = { [weak library] item in library?.historyID(for: item) ?? item.id }
        playback.fallbackOptions = { [weak library] item in library?.variants(for: item) ?? [] }
        playback.fallbackURLs = { [weak library] item in (try? library?.playbackURLs(for: item)) ?? [] }
        playback.replayChannel = { [weak library] item in library?.channel(forReplay: item) }
        browserHeight = geometry.size.height; updateColumns(geometry.size.width)
        if library.sources.isEmpty { focusID = "add-source"; systemFocus = "add-source" }
        #if os(macOS) || os(tvOS)
        // The home screen starts on the section used last.
        if showsHome { focusID = currentDockID; systemFocus = focusID }
        #endif
        #if os(tvOS)
        if showsHome || library.sources.isEmpty, let id = focusID {
            holdRemote(on: id) { !deskCovered && !modalOpen && focusID == id }
        }
        #endif
        #if FLUX_CATALOG_UI_TESTING
        if fixtureRestoreBrowsing { restoreBrowsingContext() }
        else if !library.sources.isEmpty, heldItem == nil {
            #if os(tvOS)
            // The player hands the remote over as it does when a stream opens.
            if page == .player { restorePlayerFocus() } else { systemFocus = focusID }
            #else
            systemFocus = focusID
            #endif
        }
        #if os(macOS) || os(tvOS)
        if sidebarCountries {
            // The list of countries opens on the one in use.
            focusID = library.countryCode.map { "country-\($0)" } ?? "country-all"
            systemFocus = focusID
        }
        if page == .settings {
            focusID = FluxDockItem.settings.focusID
            #if !os(tvOS)
            systemFocus = focusID
            #endif
        }
        // A folder of the dock, open as a press on its icon opens it.
        if let folder = UserDefaults.standard.string(forKey: "fluxiptv.fixture.dockFan") {
            Task { @MainActor in
                // Once the window has given its first focus, which would close it.
                try? await Task.sleep(nanoseconds: 400_000_000)
                let bar = dockPlan(hero: showsHome).arrangement
                // "dock-folder-first": the first folder of shortcuts,
                // whose identifier is made when the folder is.
                let wanted = folder == "dock-folder-first"
                    ? bar.entries.first { if case .folder = $0 { true } else { false } }?.id : folder
                guard let wanted, let entry = bar.entry(id: wanted) else { return }
                focusID = wanted
                dockActivate(entry)
            }
        }
        if page == .player, playerTracks {
            // The languages open on the audio in use.
            focusPlayerTracks()
        }
        #endif
        #if os(tvOS)
        if fixtureZapList, let id = zapFocusID { systemFocus = "zap-\(id)" }
        #endif
        if !fixtureActions.isEmpty {
            Task { @MainActor in
                try? await Task.sleep(nanoseconds: 500_000_000)
                #if os(macOS)
                // A key window receives its first native focus a little
                // after it appears, and that focus would overwrite the
                // result of keys sent before it. Off screen it never comes.
                if ProcessInfo.processInfo.environment["FLUX_CATALOG_UI_BACKGROUND"] != "1" {
                    for _ in 0..<14 where systemFocus == nil { try? await Task.sleep(nanoseconds: 50_000_000) }
                }
                let seen = { (page == .settings ? settingsKeys.focus ?? focusID : focusID) ?? "nothing" }
                #else
                let seen = { focusID ?? "nothing" }
                #endif
                // Keys follow each other closely, as a run of presses
                // does; a scenario may leave a pause between them, which
                // makes each one a fresh press that crosses an edge.
                // They are timed by the scenario, not by the clock: on a
                // hosted Mac that draws the window on screen, a key could
                // wait behind the one before longer than the pause of a
                // fresh press, and Down on the dock then went on to the
                // top of the screen, Right at the end of the top line on
                // to the dock (CI of the 0.9.17 and of the 0.9.18).
                let gap = UserDefaults.standard.double(forKey: "fluxiptv.fixture.keyGap")
                let step = gap > 0 ? gap : 0.06
                var clock = ProcessInfo.processInfo.systemUptime
                // Where each key left the selection, for the log of a
                // bench that fails where it cannot be watched.
                var trace = [seen()]
                for action in fixtureActions {
                    #if os(macOS)
                    let oldDockIcon = dockFan == nil && action == .select ? focusID : nil
                    #endif
                    if loadingCovers { library.loadingPanel(action) } else { dispatch(action, at: clock) }
                    #if os(macOS)
                    // The window can report the icon it just left while the fan's
                    // first row is mounting. Deliver that callback before the next OK.
                    if let oldDockIcon, dockFan == oldDockIcon,
                       UserDefaults.standard.bool(forKey: "fluxiptv.fixture.lateDockIconFocus") {
                        focusRelay.moved?(oldDockIcon)
                    }
                    #endif
                    try? await Task.sleep(nanoseconds: UInt64(step * 1_000_000_000))
                    clock += step
                    trace.append(seen())
                }
                print("Keys trace: " + trace.joined(separator: " › "))
                // The bench reads the selection once it is told that
                // every key has been played, however long that took.
                reportSearchFocusFixture(keysPlayed: true)
            }
        }
        if let query = fixtureSearchSubmission {
            library.search = query
            focusFirstItem()
            // Exercise the same early OK as the remote, while the
            // debounced library still exposes the previous results.
            activateFocus()
            reportSearchFocusFixture()
        }
        #else
        restoreBrowsingContext()
        #endif
    }

    private func browserEvents(geometry: GeometryProxy) -> some View {
        browserChrome(width: geometry.size.width)
        .onChange(of: playback.sleepStopID) { _, value in
            if value != nil, page == .player { stopPlayback() }
        }
        .onChange(of: library.personalDestination?.id) { _, _ in
            guard let request = library.personalDestination, request.session == library.personalSession else { return }
            personalSearchShown = false
            personalItem = nil
            showingEngines = false
            if let item = request.item {
                guard library.mayOpen(item) else { return }
                if page != .catalogue { home() }
                library.contentKind = item.kind
                if item.isSeriesCollection { loadSeries(item) } else if item.kind == .live { playItem(item) } else { showCase(item) }
            } else {
                search(); library.contentKind = request.kind
                library.applyAdvanced(request.query, languages: request.languages, order: request.order)
            }
        }
        .onChange(of: library.personalRevision) { _, _ in
            guard let item = heldItem, !library.projectionPending else { return }
            if let updated = library.catalogItem(id: item.id) {
                if updated != item { heldItem = updated; heldInfo = nil; caseDetailTask?.cancel(); requestCaseDetails(updated, token: caseToken) }
            } else { dismissCaseImmediately() }
        }
        .onChange(of: library.personalHistoryRevision) { _, _ in playback.adoptMigratedHistory(library.sessionHistory) }
        .onReceive(playback.$history) { library.updatePersonalHistory($0) }
        .onAppear { prepareBrowser(geometry: geometry) }
    }

    private func responsiveBrowser(geometry: GeometryProxy) -> some View {
        browserEvents(geometry: geometry)
        .onChange(of: geometry.size.height) { _, height in browserHeight = height; updateColumns(geometry.size.width) }
        .onChange(of: geometry.size.width) { _, width in updateColumns(width) }
        .onChange(of: library.contentKind) { _, _ in
            columnGridRequest = nil
            liveGroupSearchFocus = false; clearPreview(); updateColumns(geometry.size.width)
            restoreBrowsingContext()
        }
        .onChange(of: showRemote) { _, _ in updateColumns(geometry.size.width) }
        .onChange(of: dockPosition) { _, _ in updateColumns(geometry.size.width) }
        .onChange(of: measuredSideDockWidth) { _, _ in updateColumns(geometry.size.width) }
        .onChange(of: dockShown) { _, _ in updateColumns(geometry.size.width) }
        .onChange(of: shortcutDockVisible) { _, _ in updateColumns(geometry.size.width) }
        .onChange(of: density) { _, _ in updateColumns(geometry.size.width) }
        // The names under the sleeves, and the size of their letters, make
        // the cells taller: as many of them a row as two whole rows allow.
        .onChange(of: [catalogLook.rawValue, catalogSpacing.rawValue, sleeveNames.rawValue, String(deskNameRoom)]) { _, _ in
            updateColumns(geometry.size.width)
            recenterCatalogSelection()
        }
        // A panel folded or unfolded, or a column that the search and the
        // lists of favourites keep open: the table takes the width left.
        .onChange(of: columnFolded) { _, _ in updateColumns(geometry.size.width) }
        // The height under the line of the search: two rows of sleeves fit it.
        .onChange(of: catalogueAreaHeight) { _, _ in updateColumns(geometry.size.width) }
        #if !os(tvOS)
        #endif
    }

    private var platformCatalogue: some View {
        catalogueLayout
        #if os(macOS)
        // The desk needs room for its three columns beside the dock.
        .frame(minWidth: page == .player ? 320 : usesDesk ? 1040 : 860, minHeight: page == .player ? 180 : usesDesk ? 620 : 540)
        .background(FluxHostWindowReader(host: hostWindow))
        .onReceive(hostWindow.playbackTransferred) { _ in
            guard page == .player else { return }
            resumeChoice = nil
            homeReturn = nil
            home()
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.willEnterFullScreenNotification)) { notice in
            if hostWindow.holds(notice) { hostWindow.changing(entering: true) }
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didEnterFullScreenNotification)) { notice in
            guard hostWindow.holds(notice) else { return }
            hostWindow.changed(entered: true)
            // The green button of the window does what the key of the player
            // does; the window that it took to full screen stays there.
            if page == .player, !cinema, hostWindow.isFullScreen { wasFullscreen = true; cinema = true }
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.willExitFullScreenNotification)) { notice in
            guard hostWindow.holds(notice) else { return }
            hostWindow.changing(entering: false)
            cinema = false
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didExitFullScreenNotification)) { notice in
            if hostWindow.holds(notice) { hostWindow.changed(entered: false) }
        }
        // The application outlives its window: a film went on, heard and not
        // seen, with nothing left to stop it.
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.willCloseNotification)) { notice in
            if hostWindow.holds(notice), page == .player { stopOwnedPlayback() }
        }
        #endif
    }

    private var commandCatalogue: some View {
        platformCatalogue
        #if os(tvOS)
        // The home screen is the first one: Menu leaves the application
        // there, and returns one step everywhere else.
        // Over a list that loads it gives that up, when there is another one to show.
        .fluxExit(loadingCovers ? page != .home || library.synchronization?.hasList == true
                  : heldItem != nil || deskCovered || dockFan != nil || leavesHomePart || (page != .home && !library.sources.isEmpty)) {
            #if os(tvOS)
            // Menu first closes what stands above the screen.
            if library.alertMessage != nil { library.alertMessage = nil; return }
            if loadingCovers { library.cancelLoading(); return }
            if itemOptions != nil { itemOptions = nil; return }
            if displayPanel { displayPanel = false; return }
            #endif
            if heldItem != nil { dispatch(.back) } else { back() }
        }
        #if os(tvOS)
        // The settings pane restores its own control after a notice. A second request
        // here would hand the remote to the Settings icon in the Dock instead.
        .onChange(of: panelCovers && (page != .settings || library.alertMessage == nil)) { _, covered in
            guard !covered, !deskCovered else { return }
            if page == .player { restorePlayerFocus(); return }
            // An icon that the lists have just taken out of the dock is
            // no longer there to take the remote back.
            if let held = focusID, DockEntry.isShelfID(held), !dockEntryIDs(hero: showsHome).contains(held) { focusID = currentDockID }
            // Nor is a title taken out of the favourites on its shelf.
            if let held = HomeTileFocus(focusID), homeShelves.shelves[held.place]?.tile(id: held.tile) == nil {
                focusID = homeEntry(of: .shelf, from: held.id) ?? currentDockID
            }
            let id = deskReturnTarget ?? focusID
            let token = caseToken
            // A title holds the remote at once: the system first rests on the control nearest to
            // the panel that goes, and that was taken for a move.
            if let id, page == .catalogue ? visibleSlice.item(id: id) != nil : showsHome && HomeTileFocus(id) != nil {
                sendRemote(to: id) { caseToken == token && !deskCovered }
                return
            }
            Task { @MainActor in
                await Task.yield()
                guard caseToken == token, !deskCovered, (deskReturnTarget ?? focusID) == id else { return }
                if let id { sendRemote(to: id) { caseToken == token && !deskCovered } } else { systemFocus = id }
            }
        }
        #endif
        // Held down, the key changes the mode of the remote instead (`TVPointer`).
        .onPlayPauseCommand { FluxPointerState.shared.playPause { dispatch(.playPause) } }
        #else
        .onKeyPress(phases: [.down, .repeat, .up]) { press in
            #if os(macOS)
            if press.phase != .repeat { library.listLoading.dropsRepeats = false }
            else if library.listLoading.dropsRepeats { return .handled }
            #endif
            guard press.phase != .up else { return .ignored }
            #if os(macOS)
            if deskDismissWithKey(press.key) { return .handled }
            // No key goes past the loading panel.
            if loadingCovers { library.loadingPanel(press); return .handled }
            #endif
            #if os(macOS)
            if programmeGuide != nil {
                if let action = guideKeyAction(press) {
                    return overGuide.handle(action) ? .handled : .ignored
                }
                return .ignored
            }
            #endif
            guard !modalOpen else { return .ignored }
            #if os(macOS)
            if page == .catalogue, library.contentKind == .live, showingLiveGuide,
               !library.searchScreen, !favoritesMode, guideController.active {
                if let action = guideKeyAction(press) {
                    return guideController.handle(action) ? .handled : .ignored
                }
            }
            #endif
            if searchFocus {
                if press.key == .escape {
                    showingSearch = false; searchFocus = false
                    #if os(macOS)
                    // The field took the keys of the window with it: without a
                    // control that holds them, none of the keys is heard. The
                    // window holds them until a control takes them back, so the
                    // Escape that follows — Back, which closes the search on the
                    // icon of the bar — is heard at once.
                    windowHoldsKeys = true
                    let keysToken = caseToken
                    Task { @MainActor in
                        await Task.yield()
                        guard caseToken == keysToken else { return }
                        if systemFocus != Self.windowKeysID { systemFocus = Self.windowKeysID }
                    }
                    #endif
                    return .handled
                }
                return .ignored
            }
            if liveGroupSearchFocus {
                if press.key == .escape { liveGroupSearchFocus = false; return .handled }
                return .ignored
            }
            #if os(macOS)
            if NSApp.keyWindow?.firstResponder is NSText { return .ignored }
            // Tab walks the zones of the screen; Shift-Tab walks them back.
            if press.key == .tab || press.key == "\u{19}" {
                return cycleZone(forward: press.key == .tab && !press.modifiers.contains(.shift)) ? .handled : .ignored
            }
            #else
            if press.key == .tab || press.key == "\u{19}" { return .ignored }
            #endif
            #if os(macOS)
            // Held, Back goes straight to the home screen.
            if press.key == .escape, press.phase == .repeat { holdBack(); return .handled }
            #endif
            #if os(macOS)
            // With Command an arrow goes straight to the zone on that side.
            if press.modifiers.contains(.command), press.phase == .down {
                let way: RemoteAction? = press.key == .upArrow ? .up : press.key == .downArrow ? .down
                    : press.key == .leftArrow ? .left : press.key == .rightArrow ? .right : nil
                if let way { return jumpZone(way) ? .handled : .ignored }
            }
            #endif
            // Only a move repeats while its key is held: Space paused and
            // played on, again and again.
            if press.phase == .repeat, press.key == .return || press.key == .space || press.key == "f" { return .handled }
            if press.key == "f" && press.modifiers.contains([.command, .shift]) { dispatch(.fullscreen) }
            else if press.key == "f" && press.modifiers.contains(.command) {
                #if os(macOS) || os(tvOS)
                dockAction(.search)
                #else
                search()
                #endif
            }
            // A key held down repeats its move but never crosses an edge.
            else if press.key == .upArrow { dispatch(.up, held: press.phase == .repeat) }
            else if press.key == .downArrow { dispatch(.down, held: press.phase == .repeat) }
            else if press.key == .leftArrow { dispatch(.left, held: press.phase == .repeat) }
            else if press.key == .rightArrow { dispatch(.right, held: press.phase == .repeat) }
            else if press.key == .return { dispatch(.select) }
            else if press.key == .escape { dispatch(.back) }
            else if press.key == .space { dispatch(.playPause) }
            // O stands for OK held on a remote: the favourites, lists and
            // dock of the selected title, or the settings of the player.
            else if press.key == "o" && !press.modifiers.contains(.command) && press.phase == .down { dispatch(.options) }
            else { return .ignored }
            return .handled
        }
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        .onChange(of: settingsKeys.focus) { reportSearchFocusFixture() }
        #endif
        #if os(macOS)
        .onChange(of: library.alertMessage == nil) { _, read in
            // The message that ended a load has been read.
            if read, windowHoldsKeys { giveKeysBack() }
        }
        #endif
        #if os(macOS)
        .task {
            await Task.yield()
            if !Task.isCancelled { connectGamepad() }
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didBecomeKeyNotification)) { notice in
            if hostWindow.holds(notice) { connectGamepad() }
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didResignKeyNotification)) { notice in
            if hostWindow.holds(notice) { remoteInput.disconnect() }
        }
        .onDisappear { remoteInput.disconnect() }
        #endif
        #endif
        .fluxRemoteKeyInput(suspended: remoteBlocked || searchFocus || liveGroupSearchFocus || listNameFocus, action: mappedRemoteKey)
    }

    #if os(macOS)
    private func connectGamepad() {
        guard hostWindow.window?.isKeyWindow == true else { return }
        remoteInput.connect { action in
            guard hostWindow.window?.isKeyWindow == true else { return }
            if loadingCovers { library.loadingPanel(action) }
            else if !remoteBlocked && !searchFocus && !liveGroupSearchFocus { dispatch(action) }
        }
    }
    #endif

    /// The mapper translates physical keys once; existing product actions own
    /// navigation, playback, panels and their normal return paths.
    private func mappedRemoteKey(_ action: RemoteKeyAction, phase: RemoteKeyPhase) -> Bool {
        #if os(macOS)
        if phase == .responderTransition {
            guard !loadingCovers, !searchFocus, !liveGroupSearchFocus,
                  let direction = RemoteAction(rawValue: action.rawValue) else { return false }
            let guideAbove = programmeGuide != nil
            let catalogueGuide = page == .catalogue && !modalOpen && library.contentKind == .live
                && showingLiveGuide && !library.searchScreen && !favoritesMode && guideController.active
            guard guideAbove || catalogueGuide else { return false }
            return (guideAbove ? overGuide : guideController).returningDirection?(direction) ?? false
        }
        #endif
        guard !remoteBlocked else { return false }
        if playerSettings != nil {
            guard phase == .press || phase == .repeatPress else { return false }
            switch action {
            case .back, .home: closePlayerSettings(); return true
            case .playPause: playback.togglePause(); return true
            #if os(tvOS)
            case .up, .down, .left, .right, .select: return FluxPointerState.shared.mappedNavigation(action)
            #endif
            default: return false
            }
        }
        if listNameFocus { return false }
        if searchFocus || liveGroupSearchFocus {
            #if os(tvOS)
            // While a lazy row mounts, UIKit may briefly focus its search field during
            // an Up hold begun on a poster. Keep that physical press and its return poster.
            if phase == .hold, page == .catalogue, heldItem == nil,
               action.rawValue == dockPosition.outward.rawValue,
               let origin = catalogDirectionOriginID, visibleSlice.item(id: focusID) != nil,
               visibleSlice.item(id: origin) != nil { return focusMappedDock(origin: origin) }
            #endif
            return false
        }
        if action.isDirection, let direction = RemoteAction(rawValue: action.rawValue) {
            #if os(tvOS)
            // A second press can beat the next focus check by a few frames.
            if phase == .nativePress || phase == .press || phase == .repeatPress,
               let held = remoteHold, remoteHasReached(held) { releaseRemoteHold(held) }
            // Inside the programme strip, left and right turn a listing or a
            // synopsis page before UIKit searches for a diagonal button below.
            if programmePanel, phase == .nativePress {
                moveInProgrammes(direction)
                return true
            }
            if showsHome, phase == .nativePress, !voiceOverEnabled, !deskCovered, dockFan == nil,
               direction == .up || direction == .down, let from = focusID,
               let target = deskMove(direction, fresh: true), homePart(of: target) != homePart(of: from) {
                handEdge(to: target)
                return true
            }
            #endif
            if phase == .nativePress || phase == .press {
                if returnFromHeldDock(direction) { return true }
                catalogDirectionOriginID = visibleSlice.item(id: focusID)?.id
            }
            if phase == .nativePress { return false }
            if phase == .hold {
                guard page == .catalogue, heldItem == nil, direction == dockPosition.outward else { return false }
                return focusMappedDock(origin: catalogDirectionOriginID)
            }
            #if os(tvOS)
            if page == .settings {
                return FluxPointerState.shared.mappedNavigation(action)
            }
            #endif
            dispatch(direction, held: phase == .repeatPress)
            return true
        }
        if action == .select, phase == .hold { dispatch(.options); return true }
        guard phase == .press else { return false }
        switch action {
        case .up, .down, .left, .right: return false
        case .select:
            #if os(tvOS)
            if page == .settings {
                // Settings own their content focus, but the dock and the
                // header still use the screen's actions. Use the control
                // that actually has native focus, never a stale catalogue ID.
                if let id = FluxFocusLedger.shared.real,
                   id == DeskZone.backID || id == DeskZone.homeID || DockEntry.isShelfID(id)
                    || dockEntryIDs(hero: showsHome).contains(id) {
                    return deskActivate(id)
                }
                return FluxPointerState.shared.mappedNavigation(.select)
            }
            #endif
            dispatch(.select)
        case .back: dispatch(.back)
        case .playPause: dispatch(.playPause)
        case .home:
            #if os(macOS) || os(tvOS)
            // A fiche took it for Back, and the guide kept it.
            if page == .catalogue { holdBack() } else { dispatch(.home) }
            #else
            // Whatever stands over the picture, the player closes: it went
            // on behind the home screen.
            playerSettings = nil
            if page == .player { home() } else { dispatch(.home) }
            page = .home
            focusID = currentDockID; systemFocus = focusID
            #endif
        case .search:
            #if os(macOS) || os(tvOS)
            dockAction(.search)
            #else
            search()
            #endif
        case .settings: presentSettings()
        case .favorites: presentLists()
        case .live, .movies, .series:
            let kind: IPTVMediaKind = action == .live ? .live : action == .movies ? .movie : .series
            #if os(macOS) || os(tvOS)
            dockAction(FluxDockItem(kind: kind))
            #else
            changeKind(kind)
            #endif
        case .zones:
            #if os(macOS) || os(tvOS)
            return cycleZone(forward: true)
            #else
            return false
            #endif
        case .pointer:
            #if os(tvOS)
            let mode = FluxRemoteMode(rawValue: UserDefaults.standard.string(forKey: FluxRemoteMode.storageKey) ?? "") ?? .defaultValue
            UserDefaults.standard.set(mode.other.rawValue, forKey: FluxRemoteMode.storageKey)
            #else
            return false
            #endif
        case .dock: return focusMappedDock(origin: visibleSlice.item(id: focusID)?.id)
        }
        return true
    }
    /// Holding the arrow towards the dock remembers the cover where that
    /// physical press began, even when auto-repeat has moved since then.
    private func focusMappedDock(origin: String?) -> Bool {
        guard page != .player, heldItem == nil, !modalOpen else { return false }
        let itemID = visibleSlice.item(id: origin ?? previewID)?.id
        catalogDockReturnID = itemID
        dockReturnFocus = itemID ?? focusID
        searchFocus = false; liveGroupSearchFocus = false
        #if os(macOS) || os(tvOS)
        if !dockShown { shortcutDockVisible = true }
        #if os(macOS)
        settingsKeys.leave()
        #endif
        handDeskFocus(to: currentDockID)
        #else
        if !dockShown { shortcutDockVisible = true }
        focusID = currentDockID
        Task { @MainActor in
            await Task.yield()
            guard focusID == currentDockID else { return }
            systemFocus = focusID
        }
        #endif
        return true
    }
    #if os(tvOS)
    /// Holding the arrow had moved the list on before it led to the dock: the
    /// catalogue goes back to the title of that press, where the remote will
    /// find it. Not before the dock has the remote: a list that shows one row
    /// would take away the title that holds it.
    private func restoreHeldTitle() {
        guard page == .catalogue, heldItem == nil, !modalOpen, let item = visibleSlice.item(id: catalogDockReturnID),
              item.id != previewID else { return }
        setPreview(item)
        scrollCatalog(to: item.id, reader: scrolls.pane)
    }
    #endif
    private func returnFromHeldDock(_ direction: RemoteAction) -> Bool {
        // That cover stands on the screen of the catalogue alone: from the
        // settings, or the home screen, the way back is their own.
        guard page == .catalogue, direction == dockPosition.inward, let id = catalogDockReturnID,
              visibleSlice.item(id: id) != nil else { return false }
        #if os(macOS) || os(tvOS)
        guard focusID.map({ dockEntryIDs(hero: showsHome).contains($0) }) ?? false else { return false }
        catalogDockReturnID = nil; catalogDirectionOriginID = nil
        shortcutDockVisible = false
        handDeskFocus(to: id)
        #else
        guard FluxDockItem(focusID: focusID ?? "") != nil else { return false }
        catalogDockReturnID = nil; catalogDirectionOriginID = nil
        shortcutDockVisible = false
        focusID = id; systemFocus = id
        scrollCatalog(to: id, reader: scrolls.pane)
        #endif
        return true
    }

    private var sourceSheets: some View {
        commandCatalogue
        .fluxFormCover(isPresented: $addingSource) { AddSourceSheet(onSaved: { home() }).environmentObject(library) }
        .fluxFormCover(item: $editingSource) { source in AddSourceSheet(existing: source, onSaved: { home() }).environmentObject(library) }
        .fluxSheet(item: $presetEditor) { editor in
            PresetNameSheet(editor: editor) { name in
                if let existing = editor.existing { return library.renamePreset(existing, name: name) }
                return library.createPreset(name: name, kind: editor.kind, initialItem: editor.initialItem)
            }
        }
    }

    private var catalogueSheets: some View {
        sourceSheets
        .fluxSheet(isPresented: $showingSources) { sourcesPanel }
        .fluxSheet(isPresented: $personalSearchShown) {
            NavigationStack { PersonalSearchPanel(library: library, playback: playback) }
                .fluxWindow(radius: Desk.pt(26))
        }
        .fluxSheet(isPresented: $showingLists, onDismiss: {
            let action = afterListsDismiss
            afterListsDismiss = nil
            action?()
        }) { listsPanel }
        .fluxSheet(isPresented: $showingGroups) { groupsPanel }
        .fluxSheet(isPresented: $showingCountries) {
            LiveCountryPicker(entries: facetEntries, live: library.contentKind == .live, selection: library.countryCodes,
                              select: selectLiveCountry, close: { showingCountries = false })
        }
        #if os(macOS) || os(tvOS)
        .onChange(of: programmeGuide?.id) { previous, current in
            if previous != nil && current == nil { finishProgrammeGuide() }
        }
        #else
        .fluxSheet(item: $mobileGuideChannel) { channel in
            MobileProgrammeSearch(progress: library.guideProgress, channel: channel) { replay in mobileGuideChannel = nil; playItem(replay) }
        }
        #endif
        .fluxSheet(isPresented: $showingEngines, onDismiss: { diagnosticSettings = false }) { enginesPanel }
        .fluxSheet(item: $personalItem) { PersonalLibraryPanel(library: library, playback: playback, item: $0, chosenMark: personalMark) }
        // The list may come again while the panel of a title stands: what it was is told from here.
        .onChange(of: itemOptions) { _, item in itemOptionsMark = item.flatMap { library.titleMark(of: $0) } }
    }

    private var catalogueDialogs: some View {
        catalogueSheets.fluxDecision(catalogueDecision, dismiss: closeCatalogueDecision)
    }

    private var catalogueDecision: FluxDecision? {
        let cancel = FluxDecision.Choice("cancel", InterfaceLanguage.text("Annuler"), role: .cancel)
        if let choice = resumeChoice {
            let session = library.personalSession
            // A transfer to another window or profile can dismiss this sheet.
            func takeAnswer() -> Bool {
                guard resumeClosing == choice.id else { return false }
                resumeClosing = nil
                return resumeChoice == nil && library.personalSession == session && library.selectedSourceID == choice.item.sourceID
            }
            return FluxDecision(id: "resume", title: choice.item.name, choices: [
                .init("continue", InterfaceLanguage.format("Reprendre à %@", PlaybackController.timeLabel(choice.seconds))) {
                    guard takeAnswer() else { return }
                    answer(choice, fromBeginning: false)
                },
                .init("restart", InterfaceLanguage.text("Lire depuis le début")) {
                    if takeAnswer() { answer(choice, fromBeginning: true) }
                },
                .init("cancel", cancel.title, role: .cancel) {
                    #if os(macOS) || os(tvOS)
                    // The home screen waited under the question until now.
                    let waited = homeWaits || showsHome
                    #endif
                    guard takeAnswer() else { return }
                    #if os(macOS) || os(tvOS)
                    if let tile = choice.home {
                        if homeShelves.shelves[tile.place]?.tile(id: tile.tile) != nil { restAtHome(on: tile.id) }
                        return
                    }
                    if page != .player, heldItem == nil, returnsHome(waited: waited) { return }
                    #if os(tvOS)
                    if page == .player { restorePlayerFocus(); return }
                    #endif
                    #endif
                    showEpisodesPassedOver(choice.item)
                }
            ])
        }
        if showingNavigationMenu {
            var choices: [FluxDecision.Choice] = [
                .init("sources", InterfaceLanguage.text("Sources")) { showingSources = true },
                .init("lists", InterfaceLanguage.text("Listes et favoris")) { showingLists = true }
            ]
            #if !os(tvOS)
            choices.append(.init("remote", InterfaceLanguage.text(showRemote ? "Masquer la télécommande" : "Télécommande")) { showRemote.toggle() })
            #endif
            choices.append(.init("settings", InterfaceLanguage.text("Réglages")) { showingEngines = true })
            choices.append(cancel)
            return FluxDecision(id: "navigation", title: InterfaceLanguage.text("Navigation"), choices: choices)
        }
        if let preset = deletingPreset {
            return FluxDecision(id: "delete-list", title: InterfaceLanguage.text("Supprimer la liste ?"), choices: [
                .init("delete", InterfaceLanguage.format("Supprimer « %@ »", preset.name), role: .destructive) {
                    library.deletePreset(preset); group = nil
                }, cancel
            ])
        }
        return nil
    }

    private func closeCatalogueDecision(_ id: String) {
        switch id {
        case "resume":
            if let choice = resumeChoice { resumeClosing = choice.id; resumeChoice = nil }
        case "navigation": showingNavigationMenu = false
        case "delete-list": deletingPreset = nil
        case "notice": library.alertMessage = nil
        default: break
        }
    }

    private func leavePreviousSource() {
        cancelBrowsingRestore()
        deskHistory.reset()
        catalogAxisReturnID = nil
        catalogDirectionOriginID = nil
        catalogDockReturnID = nil
        shortcutDockVisible = false
        opensFromTheTop = false
        #if os(macOS)
        pendingFanRow = nil
        #endif
        livePreview.stop()
        resumeSlice = CatalogSlice()
        lateSeasons = []
        homeMemory.follow?.cancel()
        homeMemory.discardPicture()
        homeMemory = HomeShelfMemory()
        homeVisited = []
        homePlace = nil
        homeDestination = nil
        homeHover = nil
        homeReturn = nil
        homeTileHover = nil
        itemHomeTile = nil
        itemOptions = nil
        itemDockExtra = nil
        personalItem = nil
        guideOrigin = nil
        showingLiveGuide = false
        guideController.leave()
        dockFan = nil
        overflowChild = nil
        dockReturnFocus = nil
        columnGridRequest = nil
        searchFocus = false
        liveGroupSearchFocus = false
        personalSearchShown = false
        sidebarCountries = false
        showingCountries = false
        showingGroups = false
        afterListsDismiss = nil
        showingLists = false
        presetEditor = nil
        deletingPreset = nil
        favoriteFeedbackTask?.cancel()
        favoriteFeedbackTask = nil
        favoriteFeedback = nil
        listNameFocus = false
        newListKind = nil
        renamingList = false
        confirmingListDeletion = false
        favoritesMode = false
        // A temporary folder filter is not part of the next source's
        // stored browsing state. Keep its saved presets intact.
        if library.favoriteDockSectionID != nil { library.favoriteDockSectionID = nil }
        library.leaveSearchScreen()
    }

    private var sourceObservedCatalogue: some View {
        catalogueDialogs
        .onChange(of: library.selectedSourceID) { previous, _ in
            if previous != nil { leavePreviousSource() }
            resumeChoice = nil
            clearPreview()
            // The list kept from the last time is chosen as the application
            // opens: that does not open its catalogue. On the Apple TV of
            // David the application opened on the films, loading for some
            // twenty-five seconds, and Menu led to the home screen (2/12).
            if usesDesk && previous == nil && page == .home {
                #if os(tvOS)
                if focusID == "add-source" { handDeskFocus(to: currentDockID) }
                #endif
                return
            }
            home()
            restoreBrowsingContext()
        }
        .onChange(of: library.browsingRevision) { _, _ in restoreBrowsingContext() }
        .onChange(of: library.isLoading) { _, loading in
            if !loading && pendingBrowseRestore { restoreBrowsingContext() }
        }
        .onChange(of: library.sources.isEmpty) { _, empty in
            if empty {
                home()
                focusID = "add-source"; systemFocus = "add-source"
                #if os(tvOS)
                holdRemote(on: "add-source") { library.sources.isEmpty && !deskCovered && !modalOpen }
                #endif
            }
        }
        .onChange(of: library.selectedPresetID) { _, selected in
            clearPreview()
            if renameListID != selected { renameListID = nil }
            if deleteListID != selected { deleteListID = nil }
        }
        .onChange(of: library.search) { _, _ in clearPreview() }
        #if os(macOS) || os(tvOS)
        // A search opened by typing in the field of a section is a screen
        // that Back leaves for that section.
        .onChange(of: library.searchScreen) { _, open in
            guard open, deskHistory.places.last != .search else { return }
            if page == .catalogue {
                deskHistory.visit(favoritesMode ? .favorites : FluxDockItem(kind: library.contentKind))
            }
            recordPlace()
        }
        #endif
        .onChange(of: itemOptions?.id) { _, id in
            guard id == nil else { return }
            itemDockExtra = nil
            #if os(macOS) || os(tvOS)
            itemHomeTile = nil
            #endif
        }
        // Seen from here: the player comes with its video and leaves with it, and sees neither
        // the first one begin nor the last one end.
        .onChange(of: playback.playingItem?.id) { last, item in
            // The list waits for the end of a video, as what is kept ahead does, and what was
            // warming is let go (David, 7/12).
            library.listRefreshCheck(playing: item != nil)
            ArtworkLoader.videoIsOpen(item != nil)
            if item == nil { library.preparation.wake() } else { library.cancelGuideWarmUp() }
            if page == .player, last == nil, item != nil { offerEarlierEpisodes() }
        }
    }

    private var resultsObservedCatalogue: some View {
        sourceObservedCatalogue
        .onChange(of: group) { _, _ in
            clearPreview(); rebuildResumeSlice()
            // Left for all the titles without the remote moving (another way
            // of gathering them): the title it rests on keeps its banner.
            if let id = focusID, let item = visibleSlice.item(id: id) { setPreview(item) }
        }
        .onChange(of: library.countryCodes) { _, _ in clearPreview() }
        .onChange(of: library.catalogResults.revision) { _, _ in
            rebuildResumeSlice()
            if !library.isLoading && !library.isFiltering {
                library.catalogPage = 0
                if pendingBrowseRestore { restoreBrowsingContext() }
                resolveColumnGridEntry()
            }
        }
        .onChange(of: catalogFocusContext) { _, context in
            if let request = pendingCatalogFocus, request != context { pendingCatalogFocus = nil }
            if let request = columnGridRequest, request != context { columnGridRequest = nil }
            #if os(tvOS)
            if let request = pendingBrowseFocus, request.context != context { cancelBrowsingRestore() }
            #endif
            #if FLUX_CATALOG_UI_TESTING
            reportSearchFocusFixture()
            #endif
        }
        .onChange(of: library.isFiltering) { _, filtering in
            if !filtering {
                if columnGridRequest != nil { resolveColumnGridEntry() }
                else if pendingBrowseRestore { restoreBrowsingContext() }
                else { resolveCatalogFocus() }
            }
            #if FLUX_CATALOG_UI_TESTING
            reportSearchFocusFixture()
            #endif
        }
        .onChange(of: continueOnly) { _, _ in rebuildResumeSlice(); clearPreview() }
        .onChange(of: modalOpen) { _, open in
            if !open && pendingBrowseRestore { restoreBrowsingContext() }
        }
        .onChange(of: playback.historyRevision) { _, _ in
            if continueOnly { rebuildResumeSlice() }
        }
        .onChange(of: columns) { _, _ in
            #if os(macOS) || os(tvOS)
            guard page == .catalogue, heldItem == nil, !modalOpen, !pendingBrowseRestore,
                  let id = focusID, visibleSlice.item(id: id) != nil else { return }
            revealCatalogItem(id)
            // Sliding the categories may remount a lazy row on a new page.
            Task { @MainActor in
                await Task.yield()
                guard page == .catalogue, heldItem == nil, !modalOpen, focusID == id else { return }
                handDeskFocus(to: id)
            }
            #endif
        }
    }

    private func connectFocus() {
        focusRelay.moved = { id in nativeFocusMoved(to: id) }
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        if page == .player { hostWindow.claimPlayback(playback) }
        #endif
        #if os(tvOS)
        let pointer = FluxPointerState.shared
        pointer.catalogueRelay = focusRelay
        pointer.catalogueFocusSettled = { settleCatalogueStrips() }
        pointer.leaveCatalogueSearchUp = { leaveCatalogueSearchUp() }
        #endif
    }

    private func disconnectFocus() {
        focusRelay.moved = nil
        #if os(tvOS)
        remoteHoldToken = UUID()
        remoteHold = nil
        // A new profile can already own the pointer.
        let pointer = FluxPointerState.shared
        if pointer.catalogueRelay === focusRelay {
            pointer.catalogueRelay = nil
            pointer.catalogueFocusSettled = nil
            pointer.leaveCatalogueSearchUp = nil
        }
        #endif
    }

    private var activeCatalogue: some View {
        resultsObservedCatalogue
        // The preview follows the selection, quiet moves included.
        .background {
            FluxBrowseReader(selection: browse) {
                Color.clear.allowsHitTesting(false).accessibilityHidden(true)
                    .task(id: livePreviewKey) {
                        guard !Task.isCancelled else { return }
                        guard livePreviewAllowed, let item = livePreviewTarget, item.kind == .live else { livePreview.stop(); return }
                        do {
                            let urls = automaticLivePreview ? try library.playbackURLs(for: item) : []
                            livePreview.schedule(id: item.id, urls: urls, delay: livePreviewDelay, enabled: automaticLivePreview,
                                                 apple: playback.beginsWithApple(item, urls: urls))
                        } catch { livePreview.markUnavailable(id: item.id) }
                    }
            }
        }
        .onChange(of: scenePhase) { _, phase in
            if phase != .active {
                livePreview.stop()
                library.flushBrowsingPreferences()
            }
            // « une fois par jour ou une fois tous les 3 jours ou à chaque demarage ... ça doit
            // fonctionner » (David, 7/12) : coming back to the front checks the kept list of the
            // source on screen. A video on screen waits for its end.
            if phase == .active {
                library.listRefreshCheck(playing: playback.playingItem != nil)
                library.preparation.wake()
            }
            #if !os(macOS)
            if phase == .active { playback.appCameBack() } else { playback.appLeft() }
            #endif
            #if os(tvOS)
            // Left for the home screen of the television, the application
            // comes back on its own: "pourquoi quand je le démarre sur
            // appletv chambre il va direct dans films ? au lieu de rester à
            // l'accueil ?" (David, 1/12). A panel left open keeps its screen;
            // a list that loads stands over the home screen, and ends on it.
            if phase == .background {
                if page == .player { stopPlayback() }
                if (page == .catalogue || page == .series) && !panelOpen { showHome() }
            }
            #endif
        }
        // What is kept ahead of the library waits for the end of a video, and for the remote.
        .onAppear { connectFocus(); armPreparation() }
        // The application left open checks the kept list of its source every hour (David, 7/12).
        .task {
            while !Task.isCancelled {
                do { try await Task.sleep(nanoseconds: 3_600_000_000_000) } catch { return }
                library.listRefreshCheck(playing: playback.playingItem != nil)
            }
        }
        .onDisappear {
            disconnectFocus()
            #if !os(tvOS)
            catalogFocusTask?.cancel()
            catalogFocusTask = nil
            #endif
            pendingCatalogFocus = nil
            cancelShortcut()
            homeMemory.follow?.cancel()
            homeMemory.follow = nil
            homeMemory.discardPicture()
            caseDetailTask?.cancel()
            caseTransitionTask?.cancel()
            seriesTask?.cancel()
            entranceTask?.cancel()
            favoriteFeedbackTask?.cancel()
            playerControlsTimer.cancel()
            browseRestoreTask?.cancel()
            livePreview.stop()
            library.flushBrowsingPreferences()
        }
    }

    private func armPreparation() {
        let playback = playback, preview = livePreview, library = library
        library.preparation.isPlaying = { [weak playback, weak preview] in
            playback?.playingItem != nil || TrailerPreviewController.isOnScreen
                || preview.map { $0.phase != .idle && $0.phase != .failed } ?? false
        }
        library.preparation.rested = { [weak library] in library?.remoteRested ?? 0 }
    }

    #if !os(tvOS)
    private var remotePanel: some View {
        RemotePad(appearance: $remoteAppearance, send: { dispatch($0) }, caseSwipe: nil, close: {
            showRemote = false; remoteNavigationActive = false
        }, volume: playback.localVolume, muted: playback.muted)
    }
    #endif

    // Generated stage and artwork exist only in catalogue/series mode.
    // No decorative render passes or backdrop downloads behind video.
    private var showsWelcomeBackdrop: Bool {
        library.sources.isEmpty && page != .settings && page != .player
    }

    private var background: some View {
        ZStack {
            if page == .player || (heldItem != nil && !usesDesk) {
                Color.black.ignoresSafeArea()
            } else {
                Group {
                    #if os(macOS) || os(tvOS)
                    spaceStages
                    #else
                    FluxBackdrop(theme: theme)
                    FluxSpaceStage(space: showsWelcomeBackdrop || loadingCovers ? .home : FluxSpace(kind: library.contentKind), kind: library.contentKind)
                    #endif
                }
                // A fiche or the settings float over the same room, out of focus.
                .blur(radius: livesBlur ? backdropBlur : 0)
                .animation(stillMotion ? nil : .easeOut(duration: 0.22), value: caseExpanded)
                LinearGradient(colors: [.clear, .black.opacity(0.12)], startPoint: .center, endPoint: .bottom)
                    .ignoresSafeArea().allowsHitTesting(false)
                #if os(macOS) || os(tvOS)
                // The picture of the selected film or series, composed with
                // its own shade: it stands over the theme and its veil.
                // « Fluide » changes it at once: a fade of the whole screen is
                // drawn again at each of its pictures.
                SelectionBackdrop(picture: selectionStage.backdrop, fade: stillMotion ? 0 : SelectionStage.fade)
                    .blur(radius: livesBlur ? backdropBlur : 0)
                    .opacity(loadingCovers ? 0 : 1)
                #endif
                // Without the blur a veil keeps the room behind what is read.
                if !livesBlur, backdropBlur > 0 {
                    Color.black.opacity(backdropBlur > 20 ? 0.46 : 0.24).ignoresSafeArea().allowsHitTesting(false)
                }
            }
        }.accessibilityHidden(true)
    }
    /// A whole screen put out of focus is blurred again for every picture
    /// that moves above it. The full effects do it; a slow Apple TV dims
    /// what is behind instead, which costs it nothing.
    private var livesBlur: Bool {
        #if os(tvOS)
        richGlass && FluxAppearance.systemGlass
        #else
        richGlass
        #endif
    }
    private var backdropBlur: CGFloat {
        #if os(macOS) || os(tvOS)
        if loadingCovers { return 0 }
        if (heldItem?.isSeriesCollection == false && caseExpanded) || page == .settings { return 26 }
        return 0
        #else
        return 0
        #endif
    }
    /// Hands the remote to a control this screen returns to. A title of the
    /// catalogue comes back with the update that asks for it, and a slow
    /// Apple TV has not built it yet: it is asked until it answers.
    private func sendRemote(to id: String, reader: ScrollViewProxy? = nil, while valid: @escaping () -> Bool) {
        scrollCatalog(to: id, reader: reader)
        #if os(tvOS)
        if visibleSlice.item(id: id) != nil {
            holdRemote(on: id, inCatalogue: true, while: valid)
            return
        }
        if id == DeskZone.searchID { focusSearchField(); return }
        if id == "add-source" || id == "catalog-axis" || id == "reload" || deskHeaderIDs.contains(id)
            || (id.hasPrefix("favorite-") && favoriteListKeys.contains(id)) {
            holdRemote(on: id, while: valid)
            return
        }
        if isDeskSidebarID(id) {
            holdRemote(on: id, inColumn: true, while: valid)
            return
        }
        // An icon of the dock says when it has the remote, too, and a tile
        // of the home screen.
        if dockVisibleForRemote, FluxDockItem(focusID: id) != nil || DockEntry.isShelfID(id) || HomeTileFocus(id) != nil {
            holdRemote(on: id, while: valid)
            return
        }
        #endif
        systemFocus = id
    }
    #if os(tvOS)
    /// The dock is on screen, at the foot of a section or in the middle of
    /// the home screen: one of its icons can be asked to take the remote.
    private var dockVisibleForRemote: Bool { page != .player && !cinema && entranceItem == nil && (showsHome || dockShown || shortcutDockVisible) }
    #endif
    private func setPreview(_ item: IPTVItem) {
        // A value written again would rebuild the screen for nothing.
        if !library.isLoading && !library.isFiltering && !pendingBrowseRestore, library.browseItemID != item.id {
            library.browseItemID = item.id
        }
        guard previewID != item.id || previewItem != item else { return }
        if item.kind == .live {
            livePreview.stop()
            #if os(tvOS)
            // A remote runs down a list: the panel follows it at once. A
            // spring would redraw it for half a second after every press.
            previewID = item.id; previewItem = item
            #else
            withAnimation(reduceMotion ? nil : .spring(response: 0.38, dampingFraction: 0.86)) {
                previewID = item.id; previewItem = item
            }
            #endif
        } else { previewID = item.id; previewItem = item }
    }
    private func clearPreview() {
        previewID = nil; previewItem = nil
        catalogAxisReturnID = nil; catalogDirectionOriginID = nil; catalogDockReturnID = nil
    }
    private func selectCard(_ item: IPTVItem) {
        // A successful long press presents a sheet before release; the same
        // release must never also fire the short-press playback action.
        guard !modalOpen, entranceItem == nil else { return }
        pointerSelect(item.id); setPreview(item); openItem(item)
    }
    private func quickFavorite(_ item: IPTVItem) {
        let list = FavoritePresets.defaultID(for: item.kind)
        if !library.isFavorite(item, in: list) { library.toggleFavorite(item, in: list) }
        favoriteNotice(InterfaceLanguage.text("Ajouté aux favoris"))
    }
    private func chooseFavorites(_ item: IPTVItem, episode: IPTVItem? = nil) {
        pointerSelect(item.id)
        itemDockExtra = episode.map { DockShortcut(series: item, episode: $0) }
        itemOptions = item
    }
    /// What the dock can keep of a title, from where its lists are asked
    /// for: the title itself, the season being shown, an episode.
    private func dockChoices(for item: IPTVItem) -> [DockShortcut] {
        #if os(macOS) || os(tvOS)
        var result = [DockShortcut(item: item)]
        if item.isSeriesCollection {
            let season = heldItem?.id == item.id ? heldSeasonNumber : (page == .series && series?.id == item.id ? seasonNumber : nil)
            if let season { result.append(DockShortcut(series: item, season: season)) }
        }
        if let extra = heldShortcut(of: item), !result.contains(where: { $0.id == extra.id }) { result.append(extra) }
        return result
        #else
        return []
        #endif
    }
    private func favoriteNotice(_ message: String) {
        favoriteFeedbackTask?.cancel()
        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.15)) { favoriteFeedback = message }
        favoriteFeedbackTask = Task { @MainActor in
            try? await Task.sleep(nanoseconds: 2_000_000_000)
            guard !Task.isCancelled else { return }
            withAnimation(reduceMotion ? nil : .easeOut(duration: 0.2)) { favoriteFeedback = nil }
        }
    }
    private func requestCaseDetails(_ item: IPTVItem, token: UUID) {
        caseDetailTask?.cancel()
        caseDetailTask = Task { @MainActor in
            // A quick return cancels metadata loading before opening a connection.
            try? await Task.sleep(nanoseconds:160_000_000)
            guard !Task.isCancelled,caseToken==token else {return}
            let info=await library.info(for:item)
            guard !Task.isCancelled,caseToken==token,heldItem?.id==item.id else{return}
            heldDetails=info.details
            heldCredits=info.credits
            heldInfo=(item.id, info)
        }
    }
    private func showCase(_ item: IPTVItem, season: Int? = nil, episodeID: String? = nil, returning: Bool = false) {
        guard library.mayOpen(item) else { return }
        if item.isSeriesCollection && season == nil {loadSeries(item);return}
        caseTransitionTask?.cancel()
        let token=UUID(); caseToken=token
        searchFocus=false
        heldSeasonNumber=season;heldEpisodeID=episodeID ?? episodeToResume(in: season)
        let cached = library.knownInfo(for: item)
        let initial = cached ?? IPTVTitleInfo(item: item)
        heldDetails = initial.details
        heldCredits = initial.credits
        heldInfo = (item.id, initial)
        #if os(tvOS)
        deskReturnTarget = nil
        #endif
        returningToCase = returning
        caseExpanded = returning
        caseReleasing = false
        caseRemoteEvent = nil
        heldItem = item
        if !returning {
            caseTransitionTask = Task { @MainActor in
                await Task.yield()
                guard !Task.isCancelled, caseToken == token else { return }
                withAnimation(caseOpening) { caseExpanded = true }
            }
        }
        if cached == nil, item.xtreamStreamID != nil, library.selectedSource?.kind == .xtream {
            requestCaseDetails(item, token: token)
        } else {
            caseDetailTask?.cancel()
            caseDetailTask = nil
        }
    }
    /// On a Mac the case of a fiche flies from its sleeve and back. The
    /// sleeves of an Apple TV lean under the remote and fly nowhere: there the
    /// whole fiche, its case included, fades in and out, quickly. "quand on
    /// sort de la fiche film ou autre la pochette reste collée une demi
    /// seconde, pas beau" (David, 28/11).
    private var caseOpening: Animation? {
        if reduceMotion { return nil }
        #if os(tvOS)
        return .easeOut(duration: 0.22)
        #else
        return usesDesk ? .spring(response: 0.5, dampingFraction: 0.84) : .easeOut(duration: 0.20)
        #endif
    }
    private var caseClosing: Animation? {
        if reduceMotion { return nil }
        #if os(tvOS)
        return .easeOut(duration: 0.18)
        #else
        return usesDesk ? .spring(response: 0.38, dampingFraction: 0.9) : .easeOut(duration: 0.16)
        #endif
    }
    /// How long the fiche stays while it closes.
    private var caseClosingNanoseconds: UInt64 {
        #if os(tvOS)
        180_000_000
        #else
        usesDesk ? 380_000_000 : 180_000_000
        #endif
    }
    private func catalogueReturnID(_ id: String?) -> String {
        visibleSlice.item(id: id)?.id ?? visible.first?.id ?? emptyCatalogFocus
    }
    private func putCaseBack(reader:ScrollViewProxy?=nil) {
        guard let item=heldItem else{return}
        #if os(macOS) || os(tvOS)
        if returnsHome() { return }
        #endif
        if item.isSeriesCollection {
            home()
            let target = catalogueReturnID(item.id)
            revealCatalogItem(target)
            focusID = target
            sendRemote(to: target, reader: reader) { page == .catalogue && heldItem == nil && !modalOpen }
            return
        }
        caseDetailTask?.cancel();caseTransitionTask?.cancel()
        let token=UUID();caseToken=token
        let destination = heldSeasonNumber.map { "season-\($0)" } ?? catalogueReturnID(item.id)
        if heldSeasonNumber == nil {revealCatalogItem(destination)}
        caseTransitionTask=Task { @MainActor in
            guard !Task.isCancelled, caseToken == token else { return }
            #if os(tvOS)
            // The sleeve takes the remote back as the fiche begins to fade:
            // the screen under the fiche answers again, and being uncovered it
            // sends the remote to `focusID` (`onChange(of: deskCovered)`).
            // Left until the fiche was gone, the remote rested a moment on the
            // first control of the screen, the filter of the column, which lit
            // up, then on the first row of the column (video of the bench, 28/11).
            deskReturnTarget = visibleSlice.item(id: destination) == nil ? nil : destination
            focusID=destination;caseReleasing=true
            // With the rest of the return: alone, it drew the screen once more.
            let part = deskZone(of: destination)
            if litPart != part { litPart = part }
            #endif
            withAnimation(caseClosing) {caseExpanded=false}
            if !reduceMotion {try? await Task.sleep(nanoseconds: caseClosingNanoseconds)}
            #if os(tvOS)
            // Without the fade, the fiche waits a few frames for its sleeve.
            if reduceMotion {
                for _ in 0..<6 where FluxFocusLedger.shared.real != destination { try? await Task.sleep(nanoseconds: 16_000_000) }
            }
            // A title that the remote reached while the fiche faded is kept.
            let reached = FluxFocusLedger.shared.real.flatMap { visibleSlice.item(id: $0) == nil ? nil : $0 }
            #endif
            guard !Task.isCancelled,caseToken==token else{return}
            // A filter or reload can remove the poster during the fade.
            let fallback = heldSeasonNumber == nil ? catalogueReturnID(item.id) : destination
            #if os(tvOS)
            let returnTarget = reached ?? fallback
            // Keep one destination across uncovering the desk, removing the
            // fiche and restoring the dock; a temporary native fallback is
            // not a new choice of the user.
            deskReturnTarget = visibleSlice.item(id: returnTarget) == nil ? nil : returnTarget
            #else
            let returnTarget = fallback
            #endif
            focusID=returnTarget;heldItem=nil;heldSeasonNumber=nil;heldEpisodeID=nil;heldInfo=nil;caseReleasing=false
            // Recreate only the catalogue being returned to, then restore its
            // selected poster. No hidden grid or neighboring cases stay mounted.
            await Task.yield()
            guard !Task.isCancelled,caseToken==token,heldItem == nil else{return}
            sendRemote(to: returnTarget, reader: reader) { heldItem == nil && page != .player && caseToken == token }
        }
    }
    private func dismissCaseImmediately() {
        cancelShortcut()
        caseDetailTask?.cancel();caseTransitionTask?.cancel();caseToken=UUID()
        #if os(tvOS)
        deskReturnTarget = nil
        #endif
        heldItem=nil;heldSeasonNumber=nil;heldEpisodeID=nil;heldInfo=nil;caseExpanded=false;caseReleasing=false
    }
    private func playHeld() {
        guard let item=heldItem else{return}
        guard !item.isSeriesCollection else {return}
        series=nil;seasons=[];playItem(item)
    }
    private func playHeldEpisode(_ episode:IPTVItem, _ allSeasons:[IPTVSeason]) {
        guard let collection=heldItem,collection.isSeriesCollection else{return}
        series=collection;seasons=allSeasons;seasonNumber=episode.seasonNumber ?? heldSeasonNumber
        playItem(episode)
    }
    /// The episode a season opens on when none was asked for: the one that
    /// was being watched, or the one after the last that was watched whole.
    private func episodeToResume(in season: Int?) -> String? {
        guard let season, let episodes = seasons.first(where: { $0.number == season })?.episodes else { return nil }
        return playback.history.episodeToResume(among: episodes.map(\.id))
    }
    private func heldOverlay(_ item:IPTVItem,reader:ScrollViewProxy)->some View {
        let info = library.knownInfo(for: item) ?? (heldInfo?.id == item.id ? heldInfo?.info : nil)
        return MediaDetailPresentation(item:item,details:info?.details ?? heldDetails,
            close:{putCaseBack(reader:reader)},play:{playHeld()},
            playEpisode:{playHeldEpisode($0,$1)},favorite:{chooseFavorites(item, episode: $0)}, quickFavorite:{quickFavorite(item)},
            isFavorite:library.isFavorite(item),remoteEvent:caseRemoteEvent,
            initialSeasons:heldSeasonNumber == nil ? []:seasons,
            initialSeasonNumber:heldSeasonNumber,initialEpisodeID:heldEpisodeID,
            suspended:modalOpen, automaticallyPreview: !returningToCase,
            expanded: usesDesk ? caseExpanded : true, hero: caseHero(item),
            credits: info?.credits ?? heldCredits,
            info: info,
            seasonChanged: { number in heldSeasonNumber = number; heldEpisodeID = episodeToResume(in: number); seasonNumber = number })
        .id(item.id)
        .frame(maxWidth:.infinity,maxHeight:.infinity)
        .opacity(usesDesk || caseExpanded ? 1 : 0)
        .deskBoxed()
    }
    /// Identifier shared with the sleeve that opened this fiche.
    private func sleeveID(_ item: IPTVItem, season: Int? = nil) -> String {
        season.map { "sleeve-\(item.id)::season::\($0)" } ?? "sleeve-\(item.id)"
    }
    private func caseHero(_ item: IPTVItem) -> MediaDetailHero? {
        caseFlies ? MediaDetailHero(namespace: caseNamespace, id: sleeveID(item, season: heldSeasonNumber)) : nil
    }
    /// The case flies between a sleeve and its fiche on a Mac only (see
    /// `caseOpening`).
    private var caseFlies: Bool {
        #if os(tvOS)
        false
        #else
        usesDesk
        #endif
    }
    /// The sleeve leaves its shelf while its fiche is open.
    private func sleeveHeld(_ item: IPTVItem) -> Bool {
        usesDesk && heldItem?.id == item.id && heldSeasonNumber == nil
    }
    private var previewHero: some View {
        HStack(alignment:.center,spacing:18) {
            VStack(alignment:.leading,spacing:9) {
                if let item=previewItem {
                    Label(InterfaceLanguage.text(item.kind.frenchTitle).uppercased(),systemImage:mediaIcon(item.kind)).font(.caption.weight(.semibold)).foregroundStyle(themeAccent)
                    Text(item.name).font(.system(.largeTitle,design:.default).weight(.heavy)).lineLimit(2)
                    Text(item.group).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                    HStack(spacing:9) {
                        navButton(item.kind == .live ? "Regarder" : item.isSeriesCollection ? "Voir les saisons":"Voir la fiche",icon:item.kind == .live ? "play.fill":"film.stack",id:"hero-play",active:true) { openItem(item) }
                        navButton("Favoris et listes",icon:library.isFavorite(item) ? "star.fill" : "star",id:"hero-favorite", hold: { quickFavorite(item) }) { chooseFavorites(item) }
                    }
                } else {
                    Text("VOTRE UNIVERS").font(.caption.weight(.semibold)).tracking(3).foregroundStyle(themeAccent)
                    Text(InterfaceLanguage.text(library.contentKind.frenchTitle)).font(.largeTitle.weight(.heavy))
                    Text("Sélectionnez un contenu pour le découvrir.").font(.callout).foregroundStyle(.secondary)
                }
            }.frame(maxWidth:.infinity,alignment:.leading)
            if let item=previewItem, !compactChrome {
                ArtworkView(url:item.logoURL,fit:item.kind == .live) { Image(systemName:mediaIcon(item.kind)).font(.largeTitle).frame(maxWidth:.infinity,maxHeight:.infinity) }
                    .frame(width:110,height:142).clipped().clipShape(RoundedRectangle(cornerRadius:16))
                    .overlay(RoundedRectangle(cornerRadius:16).strokeBorder(.white.opacity(0.35),lineWidth:1))
                    .rotation3DEffect(.degrees(reduceMotion ? 0 : -7),axis:(x:0,y:1,z:0),perspective:0.7)
                    .accessibilityHidden(true)
            }
        }.padding(.horizontal,30).padding(.vertical,compactChrome ? 8 : 16)
    }

    private var compactNavigation: Bool {
        false
    }
    private var televisionLayout: Bool {
        #if os(tvOS)
        true
        #else
        false
        #endif
    }
    /// The Mac presents the desk layout: a dock for the destinations, a
    /// navigation column, and panels drawn in the window instead of sheets.
    private var usesDesk: Bool {
        #if os(macOS) || os(tvOS)
        true
        #else
        false
        #endif
    }
    /// Dock destination that stands for the screen being shown.
    private var currentDockID: String {
        #if os(macOS) || os(tvOS)
        if page == .home, let homeDestination { return homeDestination.focusID }
        #endif
        if page == .settings { return FluxDockItem.settings.focusID }
        if library.searchScreen && page != .home { return FluxDockItem.search.focusID }
        if favoritesMode && page != .home { return FluxDockItem.favorites.focusID }
        return FluxDockItem(kind: library.contentKind).focusID
    }
    /// On the Mac the form is drawn in the settings; on a television it is
    /// a screen of its own, and a sheet on a phone.
    private func presentAddSource() {
        #if os(macOS)
        openSettings(.sources, editing: .new)
        #else
        addingSource = true
        #endif
    }
    private func presentEditSource(_ source: IPTVSource) {
        #if os(macOS)
        openSettings(.sources, editing: .existing(source))
        #else
        editingSource = source
        #endif
    }
    /// Back and Home lead the header in both column layouts.
    private var deskHeaderIDs: [String] {
        return [DeskZone.backID, DeskZone.homeID] + (page == .catalogue && columnFoldable && !columnFolded ? [DeskPanel.column.foldID] : [])
    }
    /// A remote always shows what it selects; a keyboard only once it is used.
    private var focusShown: Bool {
        #if os(tvOS)
        true
        #else
        remoteNavigationActive
        #endif
    }
    /// Control that the dock and the bars draw as selected. A keyboard moves
    /// a selection of the screen. A television has a focus of its own, that
    /// each control reads from itself: the screen is not rebuilt when the
    /// remote moves, and nothing is drawn where the remote is not.
    private var shownFocusID: String? {
        #if os(tvOS)
        nil
        #else
        focusID
        #endif
    }
    /// Whether the keyboard has selected this control; never on a
    /// television, whose controls show the focus of the system.
    private func selectedByKeyboard(_ id: String) -> Bool {
        #if os(tvOS)
        false
        #else
        focusID == id
        #endif
    }
    private func presentSources() {
        #if os(macOS) || os(tvOS)
        openSettings(.sources)
        #else
        showingSources = true
        #endif
    }
    private func presentLists() {
        #if os(macOS) || os(tvOS)
        enterFavorites()
        #else
        showingLists = true
        #endif
    }
    #if os(macOS) || os(tvOS)
    private var liveGuideFilterTitle: String? {
        if let group { return group }
        if let preset = library.selectedPreset { return preset.name }
        if !library.countryCodes.isEmpty { return liveCountryTitle }
        return nil
    }

    private var liveGuideSliceToken: String {
        "\(library.selectedSourceID?.uuidString ?? "")|\(group ?? "")|\(library.selectedPresetID ?? "")|\(library.countryCodes.joined(separator: ","))|\(visibleSlice.items.count)|\(visibleSlice.items.first?.id ?? "")"
    }

    #if os(macOS)
    private func guideKeyAction(_ press: KeyPress) -> RemoteAction? {
        switch press.key {
        case .leftArrow: return .left
        case .rightArrow: return .right
        case .upArrow: return .up
        case .downArrow: return .down
        case .return: return press.phase == .repeat ? nil : .select
        case .space: return press.phase == .repeat ? nil : .playPause
        case .escape: return press.phase == .repeat ? nil : .back
        default: return nil
        }
    }
    #endif

    private func openOrToggleLiveGuide() {
        if showingLiveGuide {
            showingLiveGuide = false
            guideController.leave()
            // The tiles show no programme: nothing is asked for them.
            library.wantProgrammes(for: [])
            focusID = "live-guide"
        } else {
            livePreview.stop()
            showingLiveGuide = true
            enterLiveGuideGrid()
        }
    }

    /// - Parameter channel: the one that is asked for, rather than the one that the guide was on.
    private func enterLiveGuideGrid(on channel: String? = nil) {
        searchFocus = false; liveGroupSearchFocus = false
        columnGridRequest = nil
        #if os(tvOS)
        systemFocus = nil
        #endif
        guideController.enterGrid(on: channel)
    }

    private func exitLiveGuideToColumn() {
        guideController.leave()
        focusID = "live-guide"
        #if os(tvOS)
        systemFocus = "live-guide"
        holdRemote(on: "live-guide") { page == .catalogue && showingLiveGuide && !deskCovered && focusID == "live-guide" }
        #else
        if remoteNavigationActive { systemFocus = "live-guide" }
        #endif
    }

    private func closeLiveGuide() {
        guideController.leave()
        cancelBrowsingRestore()
        showingLiveGuide = false
        library.wantProgrammes(for: [])
        focusID = "live-guide"
        #if os(tvOS)
        systemFocus = "live-guide"
        holdRemote(on: "live-guide") { page == .catalogue && !showingLiveGuide && !deskCovered && focusID == "live-guide" }
        #else
        if remoteNavigationActive { systemFocus = "live-guide" }
        #endif
    }

    private func programmeGuidePlayerOverlay(_ request: ProgrammeGuideRequest) -> some View {
        let results = request.listed ? library.catalogResults : library.guideChannels
        return ZStack {
            Color.black.opacity(0.62)
                .ignoresSafeArea()
                #if os(macOS)
                .onTapGesture { programmeGuide = nil }
                #endif
            ProgrammeGuideView(progress: library.guideProgress, channels: request.listed ? visibleSlice : results.all,
                               initial: request.initial, mode: .playerOverlay, listRevision: results.revision,
                               controller: overGuide,
                               watch: { item in
                                   guideWatchItem = item
                                   programmeGuide = nil
                               },
                               close: { programmeGuide = nil })
                .environmentObject(library)
        }
        .transition(.opacity)
    }

    /// - Parameter tile: the tile of the home screen that it is asked of.
    private func presentProgrammeGuide(for item: IPTVItem?, from tile: HomeTileFocus? = nil) {
        let slice = visibleSlice
        let listed = library.contentKind == .live && (item == nil || slice.index(of: item?.id) != nil)
        // The catalogue of the channels has its own place for the guide, which opens on the one
        // it shows. The search, the favourites and the other screens have it above them.
        if page == .catalogue, listed, !library.searchScreen, !favoritesMode {
            if let item { setPreview(item) }
            livePreview.stop()
            showingLiveGuide = true
            enterLiveGuideGrid(on: item?.id)
            return
        }
        if page != .player { livePreview.stop() }
        guideOrigin = tile
        guideWatchItem = nil
        overGuide.active = true
        programmeGuide = ProgrammeGuideRequest(listed: page != .home && listed, initial: item)
    }

    private func finishProgrammeGuide() {
        overGuide.leave()
        if let item = guideWatchItem {
            guideWatchItem = nil
            // Its rows are gone: the player asks for the programmes of its channel.
            let goesOn = page == .player && playback.playingItem?.id == item.id
            // What shows next asks for its programmes: the channel chosen, or the one that plays
            // on under a programme seen again, whose question may be given up.
            let next = item.kind == .live ? item : page == .player ? playback.playingItem : nil
            library.wantProgrammes(for: next.map { $0.kind == .live ? [$0] : [] } ?? [])
            // A channel chosen in the guide has the screen to itself, as any
            // channel that opens; a programme seen again keeps its commands.
            if page == .player, item.kind == .live { closeProgrammes(toPicture: true) }
            if page != .player { playFromGuide(item) }
            else if !goesOn { playItem(item) }
        } else if page == .player {
            if let item = playback.playingItem, item.kind == .live {
                library.wantProgrammes(for: [item])
            }
            restoreProgrammeGuideFocus()
        } else {
            // The screen under it takes the remote back, and shows its own programmes.
            library.wantProgrammes(for: showsHome && homeWantsGuide && library.isGuideOnDemand ? homeLiveGuideChannels : [])
            #if os(macOS)
            if remoteNavigationActive { systemFocus = focusID }
            #endif
        }
    }
    /// What was chosen in the guide that stood above another screen: Back returns to that one.
    private func playFromGuide(_ item: IPTVItem) {
        let origin = guideOrigin
        if page == .catalogue, library.contentKind == .live { playItem(item) }
        else if item.kind == .live { openShortcut(DockShortcut(item: item), resuming: true, title: item, from: origin) }
        else {
            // A programme seen again belongs to its channel.
            enterSection(.live)
            homeReturn = origin
            playItem(item)
        }
    }
    #endif

    private func presentCountries() {
        #if os(macOS) || os(tvOS)
        sidebarCountries = true
        let current = library.countryCode.map { "country-\($0)" } ?? "country-all"
        #if os(tvOS)
        enterColumn(on: isDeskSidebarID(current) ? current : "country-all")
        #else
        focusID = current
        #endif
        #else
        showingCountries = true
        #endif
    }
    /// During playback the settings are glass panels above the picture, which
    /// keeps playing; elsewhere on the Mac they are a screen of the window.
    private func presentSettings(diagnostic: Bool = false) {
        #if os(macOS) || os(tvOS)
        if page == .player {
            // The commands stay where they are, under the panels.
            playerControlsTimer.cancel()
            playerTracks = false
            if !cinemaControls { cinemaControls = true }
            playerSettings = DeskSettingsRequest(page: diagnostic ? .diagnostic : nil)
        }
        else { openSettings(diagnostic ? .diagnostic : nil) }
        #else
        diagnosticSettings = diagnostic; showingEngines = true
        #endif
    }
    /// `atOnce`: a key of the settings that closes them, « Relancer le
    /// flux », leaves without the step on the bar that Back takes first.
    private func leaveSettings(atOnce: Bool = false) {
        guard page == .settings else { return }
        #if os(macOS) || os(tvOS)
        if atOnce { deskLeaveScreen() } else { deskBack() }
        #else
        page = .catalogue
        focusID = currentDockID
        systemFocus = focusID
        #endif
    }

    /// Saved sources are restored synchronously by IPTVLibrary. An empty
    /// library starts here, without reopening an import sheet after dismissal.
    private var firstSourceWelcome: some View {
        #if os(macOS) || os(tvOS)
        VStack(spacing: Desk.tv(26)) {
            Image(systemName: "play.rectangle.on.rectangle")
                .font(.system(size: Desk.tv(68), weight: .light))
                .foregroundStyle(.white.opacity(0.9)).accessibilityHidden(true)
            VStack(spacing: Desk.tv(14)) {
                Text("Bienvenue dans Dock IPTV")
                    .font(.system(size: Desk.tv(62), weight: .bold)).tracking(-Desk.tv(1.6))
                    .accessibilityAddTraits(.isHeader)
                Text("Chargez votre liste pour retrouver vos chaînes, films et séries.")
                    .font(.system(size: Desk.tv(28))).foregroundStyle(.white.opacity(0.86))
                    .frame(maxWidth: Desk.tv(700)).fixedSize(horizontal: false, vertical: true)
            }
            .multilineTextAlignment(.center)
            Button { presentAddSource() } label: {
                FluxFocused(id: "add-source", logical: selectedByKeyboard("add-source")) { focused in
                    Label("Charger une liste", systemImage: "plus")
                        .font(.system(size: Desk.tv(27), weight: .semibold))
                        .padding(.horizontal, Desk.tv(33)).frame(minWidth: Desk.tv(300), minHeight: Desk.tv(72))
                        .foregroundStyle(.black)
                        .background(.white.opacity(focused ? 1 : 0.88), in: Capsule())
                        .overlay { Capsule().inset(by: -Desk.tv(6)).stroke(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line) }
                        .contentShape(Capsule())
                }
            }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: "add-source")
                .id("add-source").accessibilityIdentifier("welcome-load-source")
                #if os(tvOS) && FLUX_CATALOG_UI_TESTING
                .background(TVCatalogControlFrameProbe(identifier: "welcome-load-source").allowsHitTesting(false))
                #endif
            HStack(spacing: Desk.tv(10)) {
                Text("Xtream Codes")
                Text(verbatim: "·").accessibilityHidden(true)
                Text("Lien M3U")
                #if os(macOS)
                Text(verbatim: "·").accessibilityHidden(true)
                Text("Fichier M3U")
                #endif
            }
            .font(.system(size: Desk.tv(21), weight: .medium)).foregroundStyle(.white.opacity(0.78))
        }
        .padding(Desk.tv(38)).frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(RadialGradient(colors: [.black.opacity(0.58), .clear], center: .center,
                                   startRadius: Desk.tv(100), endRadius: Desk.tv(690)).allowsHitTesting(false))
        .deskBoxed()
        #else
        // The drawn wall of the home is gone (David, 10/12): the welcome is laid out over a picture.
        let wall = false
        let portraitWall = false
        let short = false
        let compactWall = wall && !televisionLayout
        return VStack(spacing: televisionLayout ? 30 : short || compactWall ? 8 : 22) {
            Image(systemName: "play.tv.fill")
                .font(.system(size: televisionLayout ? 92 : short || compactWall ? 36 : 58, weight: .light))
                .foregroundStyle(.cyan)
            Text("Bienvenue dans Dock IPTV")
                .font(.system(size: televisionLayout ? 48 : 32, weight: .bold))
                .multilineTextAlignment(.center)
            let instructions = Text("Chargez votre liste pour retrouver vos chaînes, films et séries.")
                .font(.system(size: televisionLayout ? 28 : 18))
                .foregroundStyle(.white.opacity(0.78))
                .multilineTextAlignment(.center)
            if wall && !portraitWall {
                instructions.containerRelativeFrame(.horizontal) { width, _ in min(850, width * 0.31) }
            } else {
                instructions.frame(maxWidth: 850)
            }
            let sourceLayout = compactNavigation && !short ? AnyLayout(VStackLayout(spacing: portraitWall ? 4 : 10)) : AnyLayout(HStackLayout(spacing: 20))
            sourceLayout {
                Label("Xtream Codes", systemImage: "server.rack")
                Label("Lien M3U", systemImage: "link")
                #if !os(tvOS)
                Label("Fichier M3U", systemImage: "doc")
                #endif
            }.font(.system(size: televisionLayout ? 23 : 14)).foregroundStyle(.secondary)
            Button { presentAddSource() } label: {
                Label("Charger une liste", systemImage: "plus.rectangle.fill")
                    .font(.system(size: televisionLayout ? 29 : 20, weight: .semibold))
                    .padding(.horizontal, televisionLayout ? 34 : 24)
                    .padding(.vertical, televisionLayout ? 23 : short ? 9 : 16)
                    #if os(tvOS)
                    .frame(minWidth: 300)
                    #endif
                    .fluxThemedNavigation(selected: true, tint: .cyan, radius: 24)
                    .overlay(FluxFocused(id: "add-source", logical: selectedByKeyboard("add-source")) { focused in
                        RoundedRectangle(cornerRadius: 24).strokeBorder(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line)
                    })
            }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: "add-source")
                .id("add-source").accessibilityIdentifier("welcome-load-source")
                #if os(tvOS) && FLUX_CATALOG_UI_TESTING
                .background(TVCatalogControlFrameProbe(identifier: "welcome-load-source").allowsHitTesting(false))
                #endif
                .padding(.top, short || portraitWall ? 2 : 10)
        }
        .padding(short ? 10 : portraitWall ? 20 : 36).frame(maxWidth: .infinity, maxHeight: .infinity)
        .deskBoxed()
        #endif
    }

    private var liveHeader: some View { header }
    private var touchDockReplacesHeader: Bool {
        false
    }


    private var header: some View {
        FluxGlassGroup {
            HStack(spacing: compactNavigation ? 8 : 18) {
                if !compactNavigation { HStack(spacing: 8) {
                    Image(systemName: "waveform.path").font(.title2.weight(.semibold)).foregroundStyle(themeAccent)
                        VStack(alignment: .leading, spacing: 2) {
                            Text("DOCK IPTV").font(.title3.weight(.heavy)).tracking(3)
                            if !compactChrome {
                                Text(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")
                                    .font(.caption2.monospacedDigit()).foregroundStyle(.secondary)
                            }
                        }
                }.accessibilityElement(children: .combine).accessibilityLabel("Dock IPTV")
                    #if os(tvOS) && FLUX_CATALOG_UI_TESTING
                    // Read the drawn selection independently from UIKit focus
                    // without adding a focusable control to the fixture.
                    .accessibilityIdentifier("flux-catalog-logical-focus")
                    .accessibilityValue(focusID ?? "none")
                    #endif
                }
                Spacer(minLength: 0)
                if !touchDockReplacesHeader {
                    HStack(spacing: televisionLayout ? 20 : compactNavigation ? 5 : 10) {
                        ForEach(IPTVMediaKind.allCases, id: \.self) { kind in modeButton(kind) }
                        headerDestination("Recherche",symbol:"magnifyingglass",id:"search",selected:showingSearch || searchFocus || !library.search.isEmpty,tint:.cyan) {search()}
                    }
                }
                Spacer(minLength: 0)
                if compactNavigation {
                    navButton("Navigation", icon: "ellipsis", id: "navigation-more", iconOnly: true) { showingNavigationMenu = true }
                        .fluxThemedNavigation(radius: 20)
                } else {
                    HStack(spacing: 2) {
                        navButton("Sources", icon: "square.stack", id: "sources", iconOnly: true) { showingSources = true }
                        #if !os(tvOS)
                        navButton("Télécommande", icon: "appletvremote.gen1", id: "remote", active: showRemote, iconOnly: true) { showRemote.toggle() }
                        #endif
                        if televisionLayout || library.contentKind != .live || (browserHeight < 580 && !liveSidebarVisible) {
                            navButton("Listes", icon: "star", id: "lists", active: library.selectedPresetID != nil, iconOnly: true) { showingLists = true }
                        }
                        navButton("Réglages", icon: "gearshape", id: "settings", iconOnly: true) { showingEngines = true }
                    }.padding(4).fluxThemedNavigation(radius: 23)
                }
            }
        }
        .padding(.horizontal, televisionLayout ? 36 : compactNavigation ? 12 : 24)
        .padding(.top, televisionLayout ? 16 : 10).padding(.bottom, televisionLayout ? 22 : 12)
    }
    private func modeButton(_ kind: IPTVMediaKind) -> some View {
        let selected = library.contentKind == kind && page != .player
        let id = "tab-\(kind.rawValue)"
        let symbol: String = kind == .live ? "tv.fill" : kind == .movie ? "film.fill" : "square.stack.3d.up.fill"
        let title: String = kind == .live ? InterfaceLanguage.text("TV") : kind == .movie ? InterfaceLanguage.text("Films") : InterfaceLanguage.text("Séries")
        let tint: Color = kind == .live ? .cyan : kind == .movie ? .orange : .purple
        return headerDestination(title,symbol:symbol,id:id,selected:selected,tint:tint) {changeKind(kind)}
    }
    private func headerDestination(_ title:String,symbol:String,id:String,selected:Bool,tint:Color,action:@escaping ()->Void)->some View {
        let focused = focusID == id
        return Button { pointerSelect(id); action() } label: {
            let layout = browserHeight < 580 ? AnyLayout(HStackLayout(spacing: 6)) : AnyLayout(VStackLayout(spacing: 4))
            layout {
                Image(systemName: symbol).symbolRenderingMode(.hierarchical)
                    .font(.system(size: televisionLayout ? 52 : browserHeight < 580 ? 25 : compactNavigation ? 29 : 38, weight: .medium))
                Text(LocalizedStringKey(title)).font(.system(size: televisionLayout ? 25 : compactNavigation ? 12 : 15, weight: .semibold)).lineLimit(1)
            }
            .foregroundStyle(selected ? tint : .white.opacity(0.92))
            .frame(minWidth: televisionLayout ? 130 : compactNavigation ? 48 : 88, minHeight: televisionLayout ? 94 : nil)
            .padding(.horizontal, televisionLayout ? 16 : compactNavigation ? 5 : 12)
            .padding(.vertical, televisionLayout ? 16 : 12)
            .fluxThemedNavigation(selected: selected, tint: tint, radius: 21)
            .overlay {
                RoundedRectangle(cornerRadius: 21)
                    .strokeBorder(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line)
                    .allowsHitTesting(false)
            }
        }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: id).id(id)
            .scaleEffect(focused && !reduceMotion ? 1.045 : 1)
            .animation(stillMotion ? nil : .spring(response: 0.25, dampingFraction: 0.88), value: focused)
            .accessibilityLabel(LocalizedStringKey(title)).accessibilityValue(selected ? "Sélectionné" : "")
            .accessibilityIdentifier("navigation-\(id)")
            #if os(tvOS)
            .onAppear { browseFocusTargetAppeared(id) }
            .onDisappear { mountedBrowseFocusTargets.disappeared(id) }
            #endif
            #if os(tvOS) && FLUX_CATALOG_UI_TESTING
            .background(TVCatalogControlFrameProbe(identifier: "navigation-\(id)").allowsHitTesting(false))
            #endif
    }

    /// `compact`: a key of the column, of the line above the catalogue or of
    /// the foot of a page, finer since the 0.9.18 (`LiveTVScopeLabel.font`):
    /// 44 points high instead of 62.
    /// `verbatim`: the title is a name of the list, a category or a genre,
    /// written as it is in every language of the interface.
    private func navButton(_ title: String, icon: String, id: String, active: Bool = false, iconOnly: Bool = false, compact: Bool = false, hold: (() -> Void)? = nil,
                           verbatim: Bool = false, action: @escaping () -> Void) -> some View {
        let radius = Desk.tv(compact ? 13 : 16)
        let label = verbatim ? Text(verbatim: title) : Text(LocalizedStringKey(title))
        return FluxHoldButton(hold: hold, action: { pointerSelect(id); action() }) {
            FluxFocused(id: id, logical: selectedByKeyboard(id)) { focused in
                HStack(spacing: Desk.tv(6)) {
                    Image(systemName: icon)
                    #if os(macOS)
                    if !iconOnly && (!compactChrome || id.hasPrefix("tab-") || id == "categories") { label.lineLimit(1) }
                    #else
                    if !iconOnly { label.lineLimit(1) }
                    #endif
                }
                // The keys of the desk are those of a television, at the size of the window.
                .font(usesDesk ? .system(size: Desk.tv(compact ? 20 : 25), weight: .semibold) : .callout.weight(.semibold))
                .padding(.vertical, usesDesk ? Desk.tv(compact ? 10 : 16) : 10).padding(.horizontal, usesDesk ? Desk.tv(compact ? 13 : 18) : 12)
                .foregroundStyle(active ? .white : .primary)
                .background(active ? themeAccent.opacity(0.20) : Color.white.opacity(focused ? 0.13 : 0.035), in: RoundedRectangle(cornerRadius: radius))
                .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(FluxSelection.frame(focused, otherwise: Color.white.opacity(active ? 0.18 : 0.04)), lineWidth: focused ? FluxSelection.line : 1).allowsHitTesting(false))
                .fluxFocusLift(focused, in: RoundedRectangle(cornerRadius: radius))
            }
        }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: id).id(id).accessibilityLabel(label).fluxHelp(title)
            .accessibilityIdentifier("navigation-\(id)")
    }

    /// The navigation column of the desk, on every screen that shows it.
    private var liveSidebarWidth: CGFloat {
        // Wide enough for « Toutes les chaînes » and its count on one line,
        // in the finer rows of the 0.9.18 (`LiveTVScopeLabel`): 330 points
        // of a television instead of 410, which leaves the rest to the
        // sleeves, the tiles and the picture behind them.
        Desk.tv(330)
    }
    private var liveGroups: [String] {
        let term = groupSearch.trimmingCharacters(in: .whitespacesAndNewlines)
        return term.isEmpty ? groups : groups.filter { library.groupTitle($0).localizedStandardContains(term) }
    }
    /// Countries of the channels, or languages of the films and series.
    private var facetEntries: [(code: String, name: String, count: Int)] {
        let entries = library.contentKind == .live
            ? library.liveCountries.map { ($0.code, $0.name, $0.channelCount) }
            : library.mediaLanguages.map { ($0.code, $0.name, $0.titleCount) }
        if interfaceLocale.language.languageCode?.identifier != "fr" {
            return entries.map { (code: $0.0, name: facetName($0.0), count: $0.2) }.sorted { left, right in
                if left.code == LiveCountry.unknownCode { return false }
                if right.code == LiveCountry.unknownCode { return true }
                return left.name.compare(right.name, options: [.caseInsensitive], locale: interfaceLocale) == .orderedAscending
            }
        }
        return entries
    }

    private func facetName(_ code: String) -> String {
        let live = library.contentKind == .live
        let fallback = live ? LiveCountry.displayName(for: code) : MediaLanguage.displayName(for: code)
        if code == LiveCountry.unknownCode || (!live && [MediaLanguage.originalCode, MediaLanguage.multipleCode].contains(code)) {
            return InterfaceLanguage.text(fallback)
        }
        let name = live ? interfaceLocale.localizedString(forRegionCode: code) : interfaceLocale.localizedString(forLanguageCode: code)
        if let name, !name.isEmpty {
            return name.prefix(1).uppercased(with: interfaceLocale) + name.dropFirst()
        }
        return fallback
    }
    /// A catalogue whose titles carry no language label offers no such filter.
    private var facetAvailable: Bool {
        library.contentKind == .live || library.mediaLanguages.contains { $0.code != MediaLanguage.unknownCode }
    }

    private var liveCountryTitle: String {
        guard let code = library.countryCode else { return library.contentKind == .live ? "Tous les pays" : "Toutes les langues" }
        if library.countryCodes.count > 1 {
            return library.countryCodes.sorted().map { $0.uppercased() }.joined(separator: " + ")
        }
        // Films and series are filtered by the language of their label.
        if library.contentKind != .live { return facetName(code) }
        let name = facetName(code)
        return code == LiveCountry.unknownCode ? name : "\(name) · \(code)"
    }
    private var liveCountryButton: some View {
        #if os(macOS) || os(tvOS)
        let live = library.contentKind == .live
        let first = library.countryCode
        let title = first.map(facetName)
            ?? InterfaceLanguage.text(live ? "Tous les pays" : "Toutes les langues")
        let remaining = library.countryCodes.count - 1
        let button = Button { pointerSelect("countries"); presentCountries() } label: {
            FluxFocused(id: "countries", logical: selectedByKeyboard("countries")) { focused in
                HStack(spacing: Desk.tv(10)) {
                    Image(systemName: live ? "globe" : "character.bubble")
                    Text(title).lineLimit(1)
                    if remaining > 0 {
                        Text(verbatim: "+\(remaining.formatted())").monospacedDigit()
                            .font(LiveTVScopeLabel.font(17, .caption, .semibold))
                    }
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.up.chevron.down")
                        .font(LiveTVScopeLabel.font(15, .caption, .semibold))
                }
                .font(LiveTVScopeLabel.font(21, .callout, .semibold))
                .foregroundStyle(FluxSelection.ink(focused, otherwise: DeskColumnInk.function))
                .padding(.horizontal, Desk.tv(13)).frame(minHeight: Desk.tv(47))
                .background(FluxSelection.fill(focused, otherwise: DeskColumnInk.function.opacity(first == nil ? 0.11 : 0.30)),
                            in: RoundedRectangle(cornerRadius: Desk.tv(13), style: .continuous))
                .overlay {
                    RoundedRectangle(cornerRadius: Desk.tv(13), style: .continuous)
                        .strokeBorder(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false)
                }
                .contentShape(RoundedRectangle(cornerRadius: Desk.tv(13)))
            }
        }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: "countries").id("countries")
            .accessibilityIdentifier("navigation-countries")
        #else
        let button = navButton(liveCountryTitle, icon: library.contentKind == .live ? "globe.europe.africa" : "character.bubble", id: "countries",
                  active: !library.countryCodes.isEmpty, compact: usesDesk) { presentCountries() }
        #endif
        return button
        #if os(tvOS)
        .onMoveCommand { direction in
            if FluxRemoteKeys.shared.receiveMove(direction) { return }
            if direction == .right, FluxPointerState.shared.movesSelection {
                requestColumnGridEntry()
            }
        }
        #endif
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "live-country-picker"))
        #endif
        .accessibilityLabel("\(InterfaceLanguage.text(library.contentKind == .live ? "Pays" : "Langue")) : \(InterfaceLanguage.text(liveCountryTitle))")
    }
    #if os(macOS) || os(tvOS)
    private var liveGuideButton: some View {
        let id = "live-guide"
        let selected = liveScopeSelected(id)
        let hasGrid = !visible.isEmpty
        return Button {
            pointerSelect(id)
            openOrToggleLiveGuide()
        } label: {
            FluxFocused(id: id, logical: selectedByKeyboard(id)) { focused in
                LiveTVScopeLabel(title: InterfaceLanguage.text("Guide TV"), symbol: "calendar.day.timeline.left",
                                 family: .function, selected: selected, focused: focused, accent: themeAccent)
            }
        }
        .buttonStyle(FluxBareButtonStyle())
        .fluxFocus(nativeFocus, id: id)
        .id(id)
        #if os(tvOS)
        .onMoveCommand(perform: hasGrid ? { direction in
            if FluxRemoteKeys.shared.receiveMove(direction) { return }
            if direction == .right, FluxPointerState.shared.movesSelection {
                requestColumnGridEntry()
            }
        } : nil)
        #endif
        .accessibilityLabel(Text(InterfaceLanguage.text("Guide TV")))
        .accessibilityIdentifier(id)
    }
    #endif
    private func selectLiveCountry(_ code: String?) {
        library.toggleCountry(code)
        clearPreview()
    }
    private var liveScopeID: String {
        if let group { return "live-category-\(group)" }
        if let preset = library.selectedPresetID { return "live-preset-\(preset)" }
        return "group-all"
    }
    private var liveSidebarIDs: [String] {
        ["countries", "group-all"] + library.currentPresets.map { "live-preset-\($0.id)" }
            + ["live-manage-lists"] + liveGroups.map { "live-category-\($0)" }
    }
    private func selectLiveGroup(_ name: String) {
        library.selectedPresetID = nil
        continueOnly = false
        group = name
        liveGroupSearchFocus = false
        clearPreview()
        resetCatalogWindow()
    }
    private func selectLivePreset(_ id: String) {
        group = nil
        continueOnly = false
        library.selectedPresetID = id
        clearPreview()
        resetCatalogWindow()
    }
    private func toggleLiveFavorites() {
        let id = FavoritePresets.defaultID(for: .live)
        if library.selectedPresetID == id {
            library.selectedPresetID = nil
            clearPreview()
            resetCatalogWindow()
        } else { selectLivePreset(id) }
    }
    private func liveScopeSelected(_ id: String) -> Bool {
        #if os(macOS) || os(tvOS)
        if id == "live-guide" { return showingLiveGuide && !library.searchScreen && !favoritesMode }
        #endif
        if id == "group-all" { return showingAllCatalog }
        if id.hasPrefix("live-category-") { return group == String(id.dropFirst("live-category-".count)) }
        if id.hasPrefix("live-preset-") { return library.selectedPresetID == String(id.dropFirst("live-preset-".count)) }
        if id.hasPrefix("favorite-list-") {
            return library.favoriteDockSectionID == nil && library.selectedPresetID == String(id.dropFirst("favorite-list-".count))
        }
        #if os(macOS) || os(tvOS)
        // A section of the dock shown among the favourites.
        if id.hasPrefix(Self.favoriteShelfPrefix) { return id == favoriteShelfID(library.contentKind, library.favoriteDockSectionID) }
        // Where the search looks.
        if id.hasPrefix("search-kind-") { return library.searchScreen && id == Self.searchKindID(library.contentKind) }
        #endif
        if id == "continue-only" { return continueOnly }
        return false
    }
    /// What a row of the navigation column is drawn from. Its identifier
    /// names what its action does.
    private struct ScopeKey: Equatable {
        let title: String
        let symbol: String
        let id: String
        let count: Int?
        let selected: Bool
        /// Selected with the keyboard; a television shows its own focus.
        let keyboard: Bool
        /// Without titles, native focus must still reach the empty-state actions.
        let hasGrid: Bool
        let theme: VideoClubTheme
    }
    /// `identified`: the row carries its id for the tests, where no other
    /// control of the screen can carry the same one.
    private func liveScopeButton(_ title: String, symbol: String, id: String, count: Int? = nil, identified: Bool = false,
                                 family: LiveTVScopeLabel.Family = .category, starred: Bool = false,
                                 action: @escaping () -> Void) -> some View {
        let key = ScopeKey(title: title, symbol: symbol, id: id, count: count, selected: liveScopeSelected(id),
                           keyboard: selectedByKeyboard(id), hasGrid: !visible.isEmpty, theme: theme)
        return FluxStable(key) {
            let row = Button {
                pointerSelect(id); action()
                if entersGridFromScope(id) { requestColumnGridEntry() }
            } label: {
                FluxFocused(id: id, logical: key.keyboard) { focused in
                    LiveTVScopeLabel(title: title, symbol: symbol, count: count, family: family, starred: starred,
                                     selected: key.selected, focused: focused, accent: themeAccent)
                }
            }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: id, quiet: true).id(id)
                #if os(tvOS)
                .onMoveCommand(perform: key.hasGrid ? { direction in
                    if FluxRemoteKeys.shared.receiveMove(direction) { return }
                    if direction == .right, FluxPointerState.shared.movesSelection {
                        requestColumnGridEntry()
                    }
                } : nil)
                #endif
                .accessibilityLabel(family == .function ? Text(LocalizedStringKey(title)) : Text(verbatim: title))
                .accessibilityValue(key.selected ? "Sélectionné" : "")
            if identified {
                row.accessibilityIdentifier(id)
                    #if os(tvOS) && FLUX_CATALOG_UI_TESTING
                    .background(TVCatalogControlFrameProbe(identifier: id).allowsHitTesting(false))
                    #endif
            } else {
                row
            }
        }.equatable()
    }
    /// A title of the column: amber, with a line to its edge
    /// (`DeskColumnInk`). Its name is a key of the catalogue of translations.
    private func sidebarSectionTitle(_ title: String, first: Bool = false) -> some View {
        HStack(spacing: Desk.tv(10)) {
            Text(LocalizedStringKey(title)).font(LiveTVScopeLabel.font(16, .caption2, .bold)).tracking(1.5)
                .lineLimit(1).foregroundStyle(DeskColumnInk.title).layoutPriority(1)
                .accessibilityAddTraits(.isHeader)
            Rectangle().fill(DeskColumnInk.title.opacity(0.38)).frame(height: max(1, Desk.tv(1.5))).accessibilityHidden(true)
        }
        .padding(.horizontal, Desk.tv(12)).padding(.top, Desk.tv(first ? 6 : 14)).padding(.bottom, Desk.tv(4))
    }
    private var liveSidebar: some View {
        VStack(alignment: .leading, spacing: 12) {
            Label("VOTRE TÉLÉVISION", systemImage: "tv")
                .font(.caption.weight(.semibold)).tracking(1.5).foregroundStyle(DeskColumnInk.title)
                .padding(.horizontal, 10).padding(.top, 4)
            // The filter above the countries, as in the column of the desk.
            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
                TextField("Filtrer les catégories", text: $library.groupSearch)
                    .focused($liveGroupSearchFocus)
                    .onSubmit {
                        liveGroupSearchFocus = false
                        focusID = liveGroups.first.map { "live-category-\($0)" } ?? "group-all"
                        systemFocus = focusID
                    }
                if !groupSearch.isEmpty {
                    Button { groupSearch = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary) }
                        .buttonStyle(.plain).accessibilityLabel("Effacer la recherche de catégories")
                }
            }.font(.callout).padding(11)
                .background(.black.opacity(0.15), in: RoundedRectangle(cornerRadius: 13))
            liveCountryButton
            ScrollViewReader { categoryReader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 5) {
                        liveScopeButton("Toutes les chaînes", symbol: "square.grid.2x2", id: "group-all", count: library.scopeCount(), family: .function) { showAllCatalog() }
                        ForEach(library.currentPresets) { preset in
                            liveScopeButton(preset.name, symbol: preset.symbol, id: "live-preset-\(preset.id)", count: library.favoriteCount(preset), family: .function, starred: preset.isDefault) { selectLivePreset(preset.id) }
                        }
                        liveScopeButton("Gérer les listes", symbol: "slider.horizontal.3", id: "live-manage-lists", family: .function) { presentLists() }
                        sidebarSectionTitle("CATÉGORIES")
                        ForEach(liveGroups, id: \.self) { name in
                            liveScopeButton(name, symbol: "folder", id: "live-category-\(name)", count: library.scopeCount(group: name)) { selectLiveGroup(name) }
                        }
                        if liveGroups.isEmpty {
                            Text(groupSearch.isEmpty ? "Les catégories apparaîtront avec vos chaînes." : "Aucune catégorie correspondante.")
                                .font(.caption).foregroundStyle(.secondary).padding(12)
                        }
                    }.padding(.vertical, 3)
                }
                .onChange(of: focusID) { _, id in
                    if let id, liveSidebarIDs.contains(id) { categoryReader.scrollTo(id, anchor: .center) }
                }
            }
        }
        .padding(14).frame(width: liveSidebarWidth)
        .frame(maxHeight: .infinity, alignment: .top)
        .fluxWindow(radius: 25)
    }
    private var liveCompactScopes: some View {
        HStack(spacing: 8) {
            liveCountryButton
            Button { pointerSelect("categories"); showingGroups = true } label: {
                HStack(spacing: 8) {
                    Image(systemName: "line.3.horizontal.decrease")
                    (group.map { Text(verbatim: library.groupTitle($0)) } ?? Text("Catégories")).font(.callout.weight(.semibold)).lineLimit(1)
                    Image(systemName: "chevron.down").font(.caption2)
                }.padding(.horizontal, 13).padding(.vertical, 10)
            }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: "categories").id("categories")
                .fluxThemedNavigation(selected: group != nil, tint: themeAccent, radius: 17)
            Spacer(minLength: 0)
            navButton(InterfaceLanguage.text("Favoris"), icon: "star.fill", id: "favorites-quick", active: library.selectedPresetID == FavoritePresets.defaultID(for: .live), iconOnly: true) {
                toggleLiveFavorites()
            }.fluxThemedNavigation(radius: 17)
            navButton("Listes", icon: "text.badge.star", id: "lists", active: library.selectedPresetID != nil, iconOnly: true) { showingLists = true }
                .fluxThemedNavigation(radius: 17)
        }
    }
    @ViewBuilder private var liveCatalogue: some View {
        #if os(tvOS)
        liveTelevisionCatalogue
        #else
        liveDesktopCatalogue
        #endif
    }

    #if os(tvOS)
    private var televisionScopeIDs: [String] {
        ["countries", "favorites-quick", "group-all"] + groups.map { "live-category-\($0)" } + ["categories"]
    }

    /// Horizontal channel categories leave the full width for large 16:9 tiles.
    /// Only the selected tile mounts a video layer; the room remains a still image.
    private var liveTelevisionCatalogue: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(alignment: .center, spacing: 18) {
                Text("En direct").font(.system(size: 34, weight: .bold))
                Text(library.isFiltering ? InterfaceLanguage.text("Recherche…") : countLabel(visible.count, "chaîne", "chaînes"))
                    .font(.system(size: 22)).foregroundStyle(.white.opacity(0.7))
                Spacer(minLength: 10)
                Text("OK Regarder · Appui long Favoris")
                    .font(.system(size: 20)).foregroundStyle(.white.opacity(0.65))
                catalogAxisButton
                navButton("Actualiser", icon: "arrow.clockwise", id: "reload", iconOnly: true) { library.reloadSelected() }
                    .disabled(library.selectedSourceID == nil || library.isLoading)
            }
            if showingSearch {
                HStack(spacing: 16) {
                    Image(systemName: "magnifyingglass")
                    TextField(InterfaceLanguage.text("Rechercher une chaîne"), text: $library.search)
                        .focused($searchFocus).onSubmit { library.rememberSearch(); searchFocus = false; focusFirstItem() }
                    Button("Fermer") { showingSearch = false; searchFocus = false; focusFirstItem() }
                }.font(.system(size: 25)).padding(18).fluxWindow(radius: 20)
            }
            ScrollViewReader { categoryReader in
                ScrollView(.horizontal, showsIndicators: false) {
                    LazyHStack(spacing: 18) {
                        liveCountryButton
                        televisionCategory(InterfaceLanguage.text("Favoris"), id: "favorites-quick", selected: library.selectedPresetID == FavoritePresets.defaultID(for: .live)) {
                            toggleLiveFavorites()
                        }
                        televisionCategory("Toutes les chaînes", id: "group-all", selected: showingAllCatalog) { showAllCatalog() }
                        ForEach(groups, id: \.self) { name in
                            televisionCategory(library.groupTitle(name), id: "live-category-\(name)", selected: group == name) { selectLiveGroup(name) }
                        }
                        televisionCategory("Toutes les catégories", id: "categories", selected: false) {
                            showingGroups = true
                        }
                    }.padding(.horizontal, 6).padding(.vertical, 8)
                }
                .frame(height: 82)
                .onChange(of: focusID) { _, id in
                    if let id, televisionScopeIDs.contains(id) {
                        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.2)) { categoryReader.scrollTo(id, anchor: .center) }
                    }
                }
            }
            liveNotices
            liveChannelContent
        }.padding(.horizontal, 36).padding(.bottom, 20)
    }

    private func televisionCategory(_ title: String, id: String, selected: Bool, action: @escaping () -> Void) -> some View {
        let focused = focusID == id
        return Button { pointerSelect(id); action() } label: {
            Text(LocalizedStringKey(title)).font(.system(size: 25, weight: focused || selected ? .semibold : .medium))
                .lineLimit(1).frame(maxWidth: 330)
                .padding(.horizontal, 24).padding(.vertical, 17)
                .foregroundStyle(FluxSelection.ink(focused, otherwise: Color.white))
                .background(FluxSelection.fill(focused, otherwise: Color.white.opacity(selected ? 0.19 : 0.045)), in: RoundedRectangle(cornerRadius: 16))
                .overlay(alignment: .bottom) {
                    if selected { Capsule().fill(themeAccent).frame(height: 4).padding(.horizontal, 20) }
                }
        }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: id).id(id)
            .scaleEffect(focused && !reduceMotion ? 1.035 : 1)
            .animation(stillMotion ? nil : .spring(response: 0.24, dampingFraction: 0.9), value: focused)
            .accessibilityValue(selected ? "Sélectionné" : "")
    }
    #endif

    private var liveDesktopCatalogue: some View {
        FluxGlassGroup {
            HStack(alignment: .top, spacing: 18) {
                if liveSidebarVisible { liveSidebar }
                VStack(alignment: .leading, spacing: browserHeight < 700 ? 8 : 14) {
                    if browserHeight >= 700 {
                    HStack(alignment: .center, spacing: 12) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(group ?? library.selectedPreset.map(presetName) ?? InterfaceLanguage.text("Télévision"))
                                .font(.title2.weight(.bold)).lineLimit(1)
                            Text(verbatim: "\(library.selectedSource?.name ?? InterfaceLanguage.text("Votre salon TV")) · \(library.isFiltering ? InterfaceLanguage.text("Recherche…") : countLabel(visible.count, "chaîne", "chaînes"))")
                                .font(.caption).foregroundStyle(.secondary).lineLimit(1)
                        }
                        Spacer(minLength: 0)
                        catalogAxisButton
                        navButton("Actualiser", icon: "arrow.clockwise", id: "reload", iconOnly: true) { library.reloadSelected() }
                            .disabled(library.selectedSourceID == nil || library.isLoading)
                            .fluxThemedNavigation(radius: 18)
                    }.padding(.horizontal, 3)
                    }
                    HStack(spacing: 10) {
                        if browserHeight < 580 && !liveSidebarVisible {
                            liveCountryButton
                            Button { showingGroups = true } label: { Image(systemName: "line.3.horizontal.decrease") }
                                .buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: "categories").id("categories")
                                .accessibilityLabel("Catégories TV")
                        } else { Image(systemName: "magnifyingglass").foregroundStyle(.secondary) }
                        TextField(InterfaceLanguage.text("Rechercher une chaîne"), text: $library.search)
                            .focused($searchFocus).onSubmit { library.rememberSearch(); searchFocus = false; focusFirstItem() }
                        if !library.search.isEmpty {
                            Button { library.search = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary) }
                                .buttonStyle(.plain).accessibilityLabel("Effacer la recherche de chaînes")
                        }
                        if browserHeight < 700 {
                            catalogAxisButton
                            navButton("Actualiser", icon: "arrow.clockwise", id: "reload", iconOnly: true) { library.reloadSelected() }
                                .disabled(library.selectedSourceID == nil || library.isLoading)
                        }
                    }.padding(.horizontal, 16).padding(.vertical, browserHeight < 700 ? 5 : 13).fluxWindow(radius: 20)
                    if !liveSidebarVisible && browserHeight >= 580 { liveCompactScopes }
                    liveNotices
                    if let item = previewItem, item.kind == .live, visibleSlice.index(of: item.id) != nil {
                        liveSelectedChannel(item)
                    }
                    liveChannelContent
                }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            }
        }.padding(.horizontal, compactNavigation ? 12 : 24).padding(.bottom, browserHeight < 700 ? 10 : 18)
    }
    private var liveNotices: some View {
        Group {
            if playback.recoveryMode {
                HStack(spacing: 10) {
                    Image(systemName: "shield.lefthalf.filled").foregroundStyle(.orange)
                    Text("VLC s’est interrompu la dernière fois : le lecteur Apple passe en premier.").font(.caption)
                    Spacer(minLength: 4)
                    Button("Diagnostic") { presentSettings(diagnostic: true) }.buttonStyle(.bordered)
                }.padding(12).fluxWindow(radius: 16)
            }
            if let issue = library.credentialIssue, let source = library.selectedSource, source.kind != .m3uFile {
                VStack(alignment: .leading, spacing: 9) {
                    Label("Reconnecter « \(source.name) »", systemImage: "person.crop.circle.badge.exclamationmark")
                        .font(usesDesk ? Desk.font(.headline) : .headline).lineLimit(2)
                    Text(LocalizedStringKey(issue)).font(usesDesk ? Desk.font(.caption) : .caption).foregroundStyle(.secondary)
                    navButton("Reconnecter", icon: "arrow.clockwise", id: "reconnect-source") { presentEditSource(source) }
                }.padding(14).frame(maxWidth: .infinity, alignment: .leading).fluxWindow(radius: 18)
            }
        }
        .deskBoxed()
    }
    @ViewBuilder private var liveChannelContent: some View {
        if (library.isLoading || library.isFiltering) && visible.isEmpty {
            Spacer()
            ProgressView(library.isLoading ? "Chargement des chaînes…" : "Recherche…").frame(maxWidth: .infinity)
            Spacer()
        } else if visible.isEmpty {
            Spacer()
            VStack(spacing: 16) {
                Image(systemName: "tv").font(.system(size: 48, weight: .light)).foregroundStyle(themeAccent)
                Text(library.sources.isEmpty ? "Votre télévision vous attend" : "Aucune chaîne dans cette sélection")
                    .font(.title3.weight(.semibold)).multilineTextAlignment(.center)
                if library.sources.isEmpty {
                    navButton("Ajouter une source", icon: "plus", id: "add-source") { presentAddSource() }
                } else if library.credentialIssue == nil {
                    navButton("Toutes les chaînes", icon: "square.grid.2x2", id: "live-reset") { showAllCatalog() }
                }
            }.frame(maxWidth: .infinity)
            Spacer()
        } else {
            GeometryReader { geometry in
                let gap: CGFloat = televisionLayout ? 24 : 12
                let inset: CGFloat = televisionLayout ? 10 : 3
                let width = max(1, (geometry.size.width - 2 * inset - CGFloat(max(0, columns - 1)) * gap) / CGFloat(max(1, columns)))
                let rowHeight: CGFloat = televisionLayout ? max(100, width * 9 / 16 + 64) : 112
                let rows = max(1, Int(max(0, geometry.size.height - 2 * inset + 12) / (rowHeight + 12)))
                ScrollView(catalogScrollAxes) {
                    FluxContinuousCatalogGrid(items: visible, axis: catalogScrollAxis, columns: columns,
                                              horizontalRows: rows, cellWidth: width, columnSpacing: gap, rowSpacing: 12, artwork: .logo) { item in
                        liveChannel(item).frame(height: rowHeight)
                    }
                    .padding(.horizontal, inset).padding(.top, max(0, inset - 6)).padding(.bottom, inset + 6)
                }
                .id(catalogScrollAxis)
                .onChange(of: rows, initial: true) { _, value in
                    if catalogHorizontalRows != value { catalogHorizontalRows = value }
                }
            }
        }
    }
    private func liveChannel(_ item: IPTVItem) -> some View {
        FluxHoldButton(hold: { chooseFavorites(item) }, action: {
            guard !modalOpen else { return }
            #if os(tvOS)
            selectCard(item)
            #else
            pointerSelect(item.id); setPreview(item)
            #endif
        }, holdLabel: "Favoris et listes", holdHint: "Maintenir pour choisir les favoris et les listes.") {
            LiveTVChannelLabel(item: item, number: (visibleSlice.index(of: item.id) ?? 0) + 1,
                               favorite: library.isFavorite(item), highlighted: focusID == item.id,
                               accent: themeAccent,
                               preview: televisionLayout && focusID == item.id ? livePreview : nil,
                               delay: livePreviewDelay, automaticPreview: automaticLivePreview)
        }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: item.id).id(item.id)
            .accessibilityLabel(item.name).accessibilityHint(televisionLayout ? "L’aperçu démarre dans cette vignette. Valider pour regarder. Appui long pour les favoris." : "Sélectionner pour afficher l’aperçu. Regarder ouvre la chaîne. Appui long pour les favoris.")
            .accessibilityIdentifier("live-channel-\(item.id)")
            #if os(tvOS)
            .onAppear { browseFocusTargetAppeared(item.id) }
            .onDisappear { mountedBrowseFocusTargets.disappeared(item.id) }
            #endif
            #if os(tvOS) && FLUX_CATALOG_UI_TESTING
            .background(TVCatalogControlFrameProbe(identifier: "live-channel-\(item.id)").allowsHitTesting(false))
            #endif
            .zIndex(focusID == item.id ? 1 : 0)
            .animation(stillMotion ? nil : .spring(response: 0.28, dampingFraction: 0.84), value: focusID == item.id)
            #if os(macOS)
            .contextMenu {
                Button("Regarder", systemImage: "play.fill") { selectCard(item) }
                Button("Favoris et listes", systemImage: "star") { chooseFavorites(item) }
            }
            #endif
            #if !os(tvOS)
            .onHover { inside in if inside && !modalOpen { pointerSelect(item.id); setPreview(item) } }
            #endif
    }

    private func liveSelectedChannel(_ item: IPTVItem) -> some View {
        HStack(spacing: compactNavigation || browserHeight < 700 ? 12 : 20) {
                    LiveTVPreviewScreen(preview: livePreview, item: item, delay: livePreviewDelay, automatic: automaticLivePreview)
                        .frame(width: compactNavigation ? 112 : browserHeight < 580 ? 140 : browserHeight < 700 ? 220 : liveSidebarVisible ? 330 : 280)
                    liveSelectedActions(item).frame(minWidth: compactNavigation ? 120 : 160, maxWidth: .infinity, alignment: .leading)
        }
        .padding(browserHeight < 580 ? 10 : 14).fluxWindow(radius: 27)
        .shadow(color: .black.opacity(0.26), radius: 16, x: 0, y: 12)
        .transition(.scale(scale: 0.96, anchor: .bottom).combined(with: .opacity))
        .accessibilityElement(children: .contain)
    }
    private func liveSelectedActions(_ item: IPTVItem) -> some View {
        VStack(alignment: .leading, spacing: compactNavigation || browserHeight < 700 ? 6 : 10) {
            if !compactNavigation && browserHeight >= 700 {
            Label("CHAÎNE SÉLECTIONNÉE", systemImage: "tv.fill")
                .font(.caption2.weight(.semibold)).tracking(1.2).foregroundStyle(themeAccent)
            }
            Text(item.name).font(.headline).lineLimit(browserHeight < 580 ? 1 : 2)
            if browserHeight >= 580 { Text(item.group).font(.caption).foregroundStyle(.secondary).lineLimit(1) }
            HStack(spacing: compactNavigation ? 5 : 8) {
                Button { playItem(item) } label: {
                    Label("Regarder", systemImage: "play.fill").font((compactNavigation ? Font.caption : .callout).weight(.semibold))
                        .padding(.horizontal, compactNavigation ? 10 : 15).padding(.vertical, browserHeight < 700 ? 7 : 10)
                        .fluxThemedNavigation(selected: true, tint: themeAccent, radius: 17)
                }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: "live-watch").id("live-watch")
                if !compactNavigation && browserHeight >= 580 {
                navButton(InterfaceLanguage.text("Favoris"), icon: library.isFavorite(item) ? "star.fill" : "star", id: "live-favorite", iconOnly: true, hold: { quickFavorite(item) }) { chooseFavorites(item) }
                }
                LiveTVPreviewObserver(preview: livePreview) { preview in
                    if preview.hasActiveDecoder {
                        Button { preview.toggleMuted() } label: {
                            Image(systemName: preview.isMuted ? "speaker.slash.fill" : "speaker.wave.2.fill")
                                .font(.caption).padding(compactNavigation ? 7 : 10)
                        }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: "live-preview-mute").id("live-preview-mute")
                            .accessibilityLabel(preview.isMuted ? "Activer le son de l’aperçu" : "Couper le son de l’aperçu")
                    }
                }
            }
        }
    }

    @ViewBuilder private var catalogue: some View {
        #if os(macOS) || os(tvOS)
        if library.contentKind == .live { liveDeskCatalogue }
        else { mediaDeskCatalogue }
        #else
        if library.contentKind == .live { liveCatalogue }
        else { mediaCatalogue }
        #endif
    }

    private var mediaCatalogue: some View {
        VStack(alignment: .leading, spacing: 14) {
            if playback.recoveryMode {
                HStack(spacing: 12) {
                    Image(systemName: "shield.lefthalf.filled").foregroundStyle(.orange)
                    Text("VLC s’est interrompu la dernière fois : le lecteur Apple passe en premier.").font(.callout)
                    Spacer()
                    Button("Diagnostic") { presentSettings(diagnostic: true) }.buttonStyle(.bordered)
                }.padding(12).fluxWindow(radius: 14).padding(.horizontal, 28)
            }
            if showingSearch {
                HStack {
                    Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
                    TextField(InterfaceLanguage.format("Rechercher dans %@", InterfaceLanguage.text(library.contentKind.frenchTitle.lowercased())), text: $library.search)
                        .focused($searchFocus).fluxFieldStyle().onSubmit { library.rememberSearch(); searchFocus = false; focusFirstItem() }
                    Button("Effacer") { library.search = "" }
                    Button("Fermer") { showingSearch = false; searchFocus = false }
                }.padding(14).fluxWindow().padding(.horizontal, 26)
            }
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text(library.selectedPreset.map(presetName) ?? InterfaceLanguage.text(environment.title)).font(.system(.largeTitle, design: .default).weight(.bold)).lineLimit(1)
                    Text(verbatim: "\(library.selectedSource?.name ?? InterfaceLanguage.text("Bibliothèque"))  ·  \(library.isFiltering ? InterfaceLanguage.text("Recherche…") : countLabel(visible.count, "élément", "éléments"))").font(.callout).foregroundStyle(.secondary)
                    if !compactChrome {
                        Text(library.contentKind == .movie ? "À l’affiche · Choisir un film" : library.contentKind == .series ? "Les séries · Saisons et épisodes" : "En direct · Choisir une chaîne")
                            .font(.caption).foregroundStyle(.secondary)
                    }
                }
                Spacer()
                catalogAxisButton
                navButton("Actualiser", icon: "arrow.clockwise", id: "reload") { library.reloadSelected() }.disabled(library.selectedSourceID == nil || library.isLoading)
            }.padding(.horizontal, 30)
            HStack(spacing: 10) {
                navButton("Toutes", icon: "square.grid.2x2", id: "group-all", active: showingAllCatalog) { showAllCatalog() }
                navButton(group.map { library.groupTitle($0) } ?? "Catégories", icon: "line.3.horizontal.decrease", id: "categories", active: group != nil,
                          verbatim: group != nil) { showingGroups = true }
                if group != nil { Button { self.group = nil } label: { Image(systemName: "xmark.circle.fill") }.buttonStyle(.plain).accessibilityLabel("Effacer le filtre") }
                Spacer(minLength: 0)
                if library.contentKind == .movie { navButton("À reprendre", icon: "clock.arrow.circlepath", id: "continue-only", active: continueOnly) { toggleResumeFilter() } }
                if !library.sources.isEmpty { navButton(InterfaceLanguage.text("Favoris"), icon: "star.fill", id: "favorites-quick", active: library.selectedPresetID == FavoritePresets.defaultID(for: library.contentKind)) { toggleQuickFavorites() } }
            }.padding(.horizontal, 30).padding(.vertical, 2)
            if let issue = library.credentialIssue, let source = library.selectedSource, source.kind != .m3uFile {
                HStack(spacing: 12) {
                    Image(systemName: "person.crop.circle.badge.exclamationmark").font(.title2).foregroundStyle(.orange)
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Reconnecter « \(source.name) »").font(.headline)
                        Text(LocalizedStringKey(issue)).font(.caption).foregroundStyle(.secondary)
                        Text("Vos listes et favoris restent intacts.").font(.caption).foregroundStyle(.secondary)
                    }
                    Spacer(minLength: 6)
                    navButton("Reconnecter", icon: "arrow.clockwise", id: "reconnect-source") { presentEditSource(source) }
                }.padding(16).fluxWindow(radius: 16).padding(.horizontal, 30)
            }
            if library.isLoading && visible.isEmpty { Spacer(); ProgressView("Chargement du catalogue…").frame(maxWidth: .infinity); Spacer() }
            else if library.isFiltering && visible.isEmpty { Spacer(); ProgressView("Recherche…").frame(maxWidth: .infinity); Spacer() }
            else if visible.isEmpty {
                Spacer()
                VStack(spacing: 18) {
                    Image(systemName: "play.tv").font(.system(size: 54)).foregroundStyle(themeAccent)
                    Text(library.sources.isEmpty ? "Votre télévision vous attend" : library.credentialIssue != nil ? "Source à reconnecter" : "Aucun contenu").font(.title.weight(.semibold))
                    if library.sources.isEmpty { navButton("Ajouter une source", icon: "plus", id: "add-source") { presentAddSource() } }
                }.frame(maxWidth: .infinity)
                Spacer()
            } else {
                mediaCatalogGrid()
            }
        }
    }

    /// How far the frame of a list goes out of sight at its top and foot, or
    /// at its sides where it goes from left to right. In one of two rows, the
    /// row that the remote goes to next may be the one right outside of it: a
    /// lazy list had not built it, and the remote left for the dock or the
    /// search. From left to right, the next column was missing at the end of
    /// every page: the screen was built again to bring it, the list jumped a
    /// page, and the presses that fell meanwhile were lost (two in sixteen).
    private func stripBleed(rows: Int, gap: CGFloat) -> CGFloat {
        #if os(tvOS)
        usesDesk && (catalogScrollAxis == .horizontal || rows < 3) ? gap / 2 + Desk.tv(4) : 0
        #else
        0
        #endif
    }

    private func mediaCatalogGrid(horizontalRows: Int? = nil) -> some View {
        GeometryReader { geometry in
            let cells = catalogCells, columnGap = CGFloat(cells.columnGap), rowGap = CGFloat(cells.rowGap)
            let width = CGFloat(cells.cellWidth(columns: columns, width: geometry.size.width))
            let height = CGFloat(cells.cellHeight(width: width))
            let rows = horizontalRows ?? max(1, cells.rows(in: geometry.size.height, columns: columns, width: geometry.size.width))
            let pitch = catalogScrollAxis == .vertical ? height + rowGap : width + columnGap
            let across = catalogScrollAxis == .horizontal
            let bleed = stripBleed(rows: rows, gap: across ? columnGap : rowGap)
            ScrollView(catalogScrollAxes) {
                FluxContinuousCatalogGrid(items: visible, axis: catalogScrollAxis, columns: columns,
                                          horizontalRows: rows, cellWidth: width,
                                          columnSpacing: columnGap, rowSpacing: rowGap, artwork: catalogLook == .large ? .finest : .sleeve) { item in
                    card(item, height: catalogLook.isSleeve ? nil : height)
                }
                // On the desk the frame of the list holds whole strips, and
                // its edges stand around it: what scrolls past is cut there.
                .padding(.vertical, usesDesk ? (across ? rowGap / 2 : bleed) : Desk.tv(12))
                .padding(.horizontal, across ? bleed : 0)
                .fluxStrips(scrolls, pitch: pitch, bleed: bleed, axis: catalogScrollAxis)
                .fluxPointerList(horizontal: across)
                #if os(tvOS) && FLUX_CATALOG_UI_TESTING
                .background(TVCatalogControlFrameProbe(identifier: "catalog-grid-content").allowsHitTesting(false))
                #endif
            }
            .id(CatalogGridIdentity(axis: catalogScrollAxis, look: catalogLook, spacing: catalogSpacing))
            #if os(macOS)
            .scrollIndicators(.never)
            #endif
            .scrollClipDisabled(false)
            .fluxRestsOnStrips(pitch, axis: catalogScrollAxis)
            .fluxBleeds(bleed, axis: catalogScrollAxis)
            #if os(macOS) && FLUX_CATALOG_UI_TESTING
            .background(CatalogDetailControlFrameProbe(identifier: "catalog-grid-viewport").allowsHitTesting(false))
            #endif
            .padding(.horizontal, CGFloat(cells.inset) - (across ? columnGap / 2 : 0))
            .padding(.vertical, usesDesk ? CGFloat(cells.outerEdge) : 0)
            .clipped()
            .onChange(of: rows, initial: true) { _, value in
                if catalogHorizontalRows != value { catalogHorizontalRows = value }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("desk-catalog-viewport")
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "catalog-grid-viewport", reportsGeometry: true).allowsHitTesting(false))
        #endif
        .deskBoxed()
    }

    /// Another look is another list: its cells have other sizes.
    private struct CatalogGridIdentity: Hashable {
        let axis: CatalogScrollAxis
        let look: CatalogLook
        let spacing: CatalogSpacing
    }

    /// What a sleeve of the catalogue is drawn from.
    private struct CardKey: Equatable {
        let item: IPTVItem
        let look: CatalogLook
        /// That of a card; a sleeve is as tall as its width says.
        let height: CGFloat?
        /// The full effects: the focus is animated.
        let rich: Bool
        /// Selected with the keyboard; a television shows its own focus.
        let selected: Bool
        let favorite: Bool
        /// Share already watched of a title that can be resumed.
        let progress: Double?
        let watched: Bool
        /// The fiche has taken this sleeve out of the catalogue.
        let held: Bool
        let expanded: Bool
        let theme: VideoClubTheme
        let desk: Bool
        let television: Bool
        let reduceMotion: Bool
        /// The name and the year under the sleeve. The screens of the desk
        /// name the selected title in their banner instead, as Plex does.
        let caption: Bool
        /// The room of its name alone under the sleeve of a screen of the
        /// desk, when the settings ask for it (« Noms sous les jaquettes »,
        /// 15/12); 0 without. The cells stand at the height they are counted:
        /// the strips of the grid follow each other at that pitch.
        let nameRoom: CGFloat
    }

    private func card(_ item: IPTVItem, height: CGFloat? = nil) -> some View {
        let entry = playback.history.entries[library.historyID(for: item)]
        #if os(macOS)
        let held = sleeveHeld(item)
        let selected = remoteNavigationActive ? focusID == item.id : hoveredCatalogItemID == item.id
        #else
        let selected = selectedByKeyboard(item.id)
        let held = false
        #endif
        let key = CardKey(item: item, look: catalogLook, height: height, rich: focusMotion, selected: selected,
                          favorite: library.isFavorite(item), progress: entry.flatMap { $0.resumable ? $0.fraction : nil },
                          watched: entry?.completed == true, held: held, expanded: held && caseExpanded, theme: theme,
                          desk: usesDesk, television: televisionLayout, reduceMotion: reduceMotion,
                          caption: !usesDesk && sleeveNames == .shown, nameRoom: usesDesk && sleeveNames == .shown ? CGFloat(deskNameRoom) : 0)
        return FluxStable(key) { cardBody(item, key: key) }.equatable()
    }

    /// Rebuilt only when `key` changes: a move of the remote leaves every
    /// sleeve alone but the two it concerns, which read the focus themselves.
    private func cardBody(_ item: IPTVItem, key: CardKey) -> some View {
        FluxProbe.hit("sleeve")
        let favorite = key.favorite
        return ZStack(alignment: .topTrailing) {
            FluxHoldButton(hold: { chooseFavorites(item) }, action: { selectCard(item) },
                           holdLabel: "Favoris et listes", holdHint: "Maintenir pour choisir les favoris et les listes.") {
                FluxFocused(id: item.id, logical: key.selected) { focused in
                    if !key.look.isSleeve { titleCard(item, key: key, focused: focused) } else {
                    VStack(alignment: .leading, spacing: Desk.tv(8)) {
                        CatalogSleeveArtwork(item: item, titled: !key.caption && key.nameRoom == 0, fillsCell: key.desk, size: key.look == .large ? .finest : .sleeve)
                        .aspectRatio(2.0/3.0, contentMode: .fit)
                        // Only the selected title says where it is drawn again above its neighbours.
                        .background {
                            if focused && key.desk && !key.held {
                                Color.clear.anchorPreference(key: CatalogLiftAnchor.self, value: .bounds) { CatalogLiftAnchor.Entry(item: item, bounds: $0) }
                            }
                        }
                        .overlay(alignment: .topLeading) {
                            if key.watched {
                                Image(systemName: "checkmark.circle.fill")
                                    .foregroundStyle(.white, .green).font(Desk.font(.title3, .bold))
                                    .padding(Desk.tv(9)).allowsHitTesting(false)
                            }
                        }
                        // Without a caption, what was watched of it reads on the sleeve.
                        .overlay(alignment: .bottom) {
                            if !key.caption, let progress = key.progress {
                                ProgressView(value: progress).tint(themeAccent)
                                    .padding(.horizontal, Desk.tv(12)).padding(.bottom, Desk.tv(10))
                                    .allowsHitTesting(false)
                            }
                        }
                        #if os(macOS)
                        .matchedGeometryEffect(id: sleeveID(item), in: caseNamespace, properties: .frame, anchor: .center,
                                               isSource: !key.expanded)
                        .opacity(key.held ? 0 : 1)
                        #endif
                        .overlay { if focused && !key.desk { FluxSelectionFrame(radius: CatalogSleeveArtwork.radius) } }
                        .frame(maxWidth: .infinity)
                        if key.nameRoom > 0 {
                            Text(TitleFacts.printed(name: item.name, year: item.details.year).title)
                                .font(Desk.font(.callout, .semibold)).foregroundStyle(.white.opacity(0.9))
                                .lineLimit(2).multilineTextAlignment(.leading)
                                .padding(.horizontal, Desk.tv(2))
                                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                                .frame(height: max(0, key.nameRoom - Desk.tv(8)))
                                .clipped()
                                .accessibilityHidden(true)
                        }
                        if key.caption {
                            Text(item.name).font(Desk.font(.callout, .semibold)).lineLimit(2, reservesSpace: true).frame(maxWidth: .infinity, alignment: .leading)
                            #if os(tvOS)
                                .fixedSize(horizontal: false, vertical: true).layoutPriority(1)
                            #endif
                            HStack(spacing: Desk.tv(5)) {
                                Text(CasePackageFormat.resolve(year: item.details.year).title)
                                    .font(.system(size: key.desk ? Desk.tv(15) : 9, weight: .semibold, design: .rounded))
                                    .padding(.horizontal, Desk.tv(5)).padding(.vertical, Desk.tv(2))
                                    .background(.white.opacity(0.09), in: RoundedRectangle(cornerRadius: Desk.tv(3)))
                                Text(item.group).font(Desk.font(.caption)).lineLimit(1)
                            }.foregroundStyle(.secondary)
                            #if os(tvOS)
                                .fixedSize(horizontal: false, vertical: true).layoutPriority(1)
                            #endif
                            if let progress = key.progress {
                                ProgressView(value: progress).tint(themeAccent)
                                #if os(tvOS)
                                    .layoutPriority(1)
                                #endif
                            }
                        }
                    }
                    .padding(.horizontal, Desk.tv(1)).padding(.vertical, Desk.tv(2))
                    .scaleEffect(!key.desk && focused ? Desk.catalogSelectionScale : 1)
                    .animation(key.reduceMotion || !key.rich ? nil : .easeOut(duration: 0.14), value: focused)
                    #if os(macOS) && FLUX_CATALOG_UI_TESTING
                    .background(CatalogDetailControlFrameProbe(identifier: "catalog-card-\(item.id)", selected: focused).allowsHitTesting(false))
                    #endif
                    }
                }
            }.buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: item.id, quiet: true).id(item.id)
                .accessibilityIdentifier("catalog-card-\(item.id)")
                #if os(tvOS)
                .onAppear { browseFocusTargetAppeared(item.id) }
                .onDisappear { mountedBrowseFocusTargets.disappeared(item.id) }
                .onMoveCommand { direction in handleCatalogMove(direction, from: item.id) }
                #endif
                #if os(tvOS) && FLUX_CATALOG_UI_TESTING
                .background(TVCatalogControlFrameProbe(identifier: "catalog-card-\(item.id)").allowsHitTesting(false))
                #endif
                #if os(macOS)
                .background { catalogPointerArea(item) }
                .onDisappear { if hoveredCatalogItemID == item.id { hoveredCatalogItemID = nil } }
                .contextMenu {
                    TitleActionMenu(actions: { titleActions(for: item) }, act: { perform($0, on: item) })
                    Divider()
                    Button("Favoris et listes…") { chooseFavorites(item) }
                    if key.watched || key.progress != nil {
                        Button("Recommencer") {
                            if item.isSeriesCollection { loadSeries(item) }
                            else { beginPlayback(item, fromBeginning: true) }
                        }
                    }
                }
                #endif
                .accessibilityLabel(item.name)
                .accessibilityValue(key.watched ? "Vu" : key.progress != nil ? "À reprendre" : "")
                .accessibilityHint("Cliquer pour ouvrir. Maintenir pour choisir les favoris et les listes.")
            #if os(tvOS)
            if favorite { Image(systemName: "star.fill").foregroundStyle(.yellow).padding(9).background(.black.opacity(0.75), in: Circle()).padding(13).allowsHitTesting(false) }
            #else
            if key.desk && !key.selected {
                // At rest a Mac shows what a television shows: the star of a
                // favourite. The keys of a pointer come with the pointer.
                if favorite {
                    Image(systemName: "star.fill").font(.system(size: Desk.tv(29))).foregroundStyle(.yellow)
                        .padding(Desk.tv(9)).background(.black.opacity(0.75), in: Circle()).padding(Desk.tv(13)).allowsHitTesting(false)
                }
            } else {
                let side: CGFloat = key.desk ? Desk.tv(47) : 29
                HStack(spacing: key.desk ? Desk.tv(8) : 6) {
                    FluxHoldButton(hold: { quickFavorite(item) }, action: { chooseFavorites(item) }) {
                        Image(systemName: favorite ? "star.fill" : "star").font(key.desk ? .system(size: side * 0.5) : .body).foregroundStyle(favorite ? .yellow : .white)
                            .frame(width: side, height: side).background(.black.opacity(0.72), in: Circle())
                    }.buttonStyle(.plain).accessibilityLabel("Choisir les favoris et les listes")
                    Button { chooseFavorites(item) } label: {
                        Image(systemName: "ellipsis").font(key.desk ? .system(size: side * 0.5) : .body).foregroundStyle(.white)
                            .frame(width: side, height: side).background(.black.opacity(0.72), in: Circle())
                    }.buttonStyle(.plain).accessibilityLabel("Listes et options")
                }.padding(key.desk ? Desk.tv(13) : 13)
            }
            #endif
        }
    }

    /// A wide card, or a row of the list. It keeps its place under the remote:
    /// its frame stands in the room around it, and nothing grows.
    private func titleCard(_ item: IPTVItem, key: CardKey, focused: Bool) -> some View {
        let height = max(1, (key.height ?? Desk.tv(112)) - 2 * Desk.tv(2))
        return CatalogTitleCard(item: item, wide: key.look == .wide, height: height, progress: key.progress, watched: key.watched,
                                selected: focused, accent: themeAccent, library: library)
            #if os(macOS)
            // Its fiche opens from its sleeve, as it does from a shelf.
            .overlay(alignment: .leading) {
                Color.clear.frame(width: CatalogTitleCard.sleeveWidth(height: height), height: max(1, height - 2 * CatalogTitleCard.margin))
                    .matchedGeometryEffect(id: sleeveID(item), in: caseNamespace, properties: .frame, anchor: .center, isSource: !key.expanded)
                    .padding(.leading, CatalogTitleCard.margin).allowsHitTesting(false)
            }
            #endif
            .padding(.horizontal, Desk.tv(1)).padding(.vertical, Desk.tv(2))
            #if os(macOS) && FLUX_CATALOG_UI_TESTING
            .background(CatalogDetailControlFrameProbe(identifier: "catalog-card-\(item.id)", selected: focused).allowsHitTesting(false))
            #endif
    }

    private var seriesDetail: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .center, spacing: 18) {
                navButton("Retour aux séries", icon: "chevron.backward", id: "series-back") { back() }
                VStack(alignment: .leading, spacing: 4) {
                    (series.map { Text(verbatim: $0.name) } ?? Text("Série")).font(Desk.font(.title2, .bold)).lineLimit(2)
                    Text(episodesLoading ? "Chargement des épisodes…" : "Épisodes")
                        .font(Desk.font(.callout)).foregroundStyle(.secondary)
                }.frame(maxWidth: .infinity, alignment: .leading)
                if let series {
                    navButton("Favoris et listes", icon: "star", id: "series-favorite", hold: { quickFavorite(series) }) { itemOptions = series }
                }
            }.padding(.horizontal, 24).padding(.top, 6)
            if episodesLoading {
                Spacer(); ProgressView("Chargement des saisons…").frame(maxWidth: .infinity); Spacer()
            } else if episodesFailed {
                Spacer()
                VStack(spacing: 12) {
                    Text("Les saisons n’ont pas pu être chargées.").foregroundStyle(.secondary)
                    navButton("Réessayer", icon: "arrow.clockwise", id: "series-retry") { if let series { loadSeries(series) } }
                }.frame(maxWidth: .infinity)
                Spacer()
            } else if seasons.isEmpty {
                Spacer()
                Text("Le fournisseur n’a communiqué aucune saison pour cette série.")
                    .foregroundStyle(.secondary).frame(maxWidth: .infinity).padding(24)
                Spacer()

            }
        }.frame(maxWidth: .infinity, maxHeight: .infinity)
        .deskBoxed()
    }

    /// Windowed and fullscreen playback share the same edge-to-edge surface.
    /// Chrome floats above the image; showing it never resizes the video.
    private var playerPage: some View {
        GeometryReader { geometry in
            ZStack {
                PlayerSurface(playback: playback, immersive: cinema, quiet: liveBannerShown)
                    #if os(tvOS)
                    // The picture fills the television. What is written over
                    // it keeps to the safe area.
                    .ignoresSafeArea()
                    #endif
                    .contentShape(Rectangle())
                    #if FLUX_CATALOG_UI_TESTING
                    .overlay { if fixturePictureStandIn { FluxSpaceStage(space: .movie, kind: .movie) } }
                    #endif
                    #if !os(tvOS)
                    .focusable().focused(nativeFocus, equals: "cinema-controls")
                    .id("cinema-controls").focusEffectDisabled()
                    .onTapGesture {
                        // A click beside the list of channels closes it.
                        if zapListVisible { closeZapList() }
                        else if playerControlsVisible { hidePlayerControls() }
                        else { zapSurfing = false; revealPlayerControls() }
                    }
                    #endif
                #if os(tvOS)
                if !playerControlsVisible && !playerCovered {
                    // An invisible native focus target lets Select restore the
                    // controls without keeping a permanent badge over the film.
                    // It never stands under a panel: it would take the remote
                    // from the settings as soon as the commands hide.
                    Button {
                        // Over the bare picture the remote presses this
                        // invisible target, and the native press never reaches
                        // dispatch: the cards of the end of an episode answer
                        // OK here first, as in dispatch (David, 9/12).
                        if nextEpisodeCountdown != nil { playNextEpisode(); return }
                        if earlierOffer != nil { acceptEarlierOffer(); return }
                        if !openCurrentProgrammeDetails() { revealPlayerControls(focus: true) }
                    } label: {
                        FluxFocused(id: "cinema-controls", logical: false) { _ in Color.clear.contentShape(Rectangle()) }
                    }
                    .buttonStyle(FluxBareButtonStyle())
                    .focusEffectDisabled()
                    .focused(nativeFocus, equals: "cinema-controls")
                    .id("cinema-controls")
                    .accessibilityLabel("Afficher les commandes")
                    .accessibilityIdentifier("player-catcher")
                    #if FLUX_CATALOG_UI_TESTING
                    .background(TVCatalogControlFrameProbe(identifier: "player-catcher").allowsHitTesting(false))
                    #endif
                    .onMoveCommand { direction in
                        if FluxRemoteKeys.shared.receiveMove(direction) { return }
                        switch direction {
                        case .left: dispatch(.left)
                        case .right: dispatch(.right)
                        case .up: dispatch(.up)
                        case .down: dispatch(.down)
                        @unknown default: break
                        }
                    }
                }
                #endif
                if playerChromeShown {
                    PlayerScrim().transition(.opacity)
                    FluxGlassGroup {
                        VStack(spacing: 0) {
                            playerHeading
                            Spacer(minLength: 0)
                            if playerTracks { playerTracksPanel.transition(.opacity) }
                            else { playerBar.transition(.opacity) }
                        }
                        .padding(playerChromeInset)
                    }
                    .transition(.opacity)
                }
                if liveBannerShown {
                    // What is written at the foot stays readable over a bright picture.
                    PlayerScrim(top: false).transition(.opacity)
                    VStack { Spacer(); liveBanner }
                        .allowsHitTesting(false).transition(.opacity)
                }
                #if os(macOS) || os(tvOS)
                if programmePanel, !guideOverPicture {
                    PlayerScrim(top: false)
                    #if os(macOS)
                    if geometry.size.height < Desk.pt(330) {
                        ScrollView { programmeBrowser.padding(8) }
                    } else {
                        VStack { Spacer(minLength: 0); programmeBrowser.padding(playerChromeInset) }
                    }
                    #else
                    VStack { Spacer(minLength: 0); programmeBrowser.padding(playerChromeInset) }
                    #endif
                }
                #endif
                if zapListVisible, zapListAvailable {
                    zapList
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: zapListAlignment)
                        .transition(zapListTransition)
                }
                if let offer = earlierOffer {
                    earlierOfferCard(offer)
                        .padding(playerChromeInset)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
                        .transition(.opacity)
                }
                if let seconds = nextEpisodeCountdown, let next = nextEpisodeTarget {
                    nextEpisodeCard(seconds: seconds, next: next)
                        .padding(playerChromeInset)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                        .transition(.opacity)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(.black)
            #if !os(tvOS)
            .animation(stillMotion ? nil : .spring(response: 0.32, dampingFraction: 0.88), value: zapListVisible)
            .onContinuousHover { phase in
                if case .active(let location) = phase {
                    #if os(macOS)
                    // SwiftUI reports a hover when a new player window opens
                    // under a stationary pointer. Keep channel keys on the picture.
                    if programmePanel || (zapSurfing && keyboardPointer == NSEvent.mouseLocation) { return }
                    #endif
                    // The pointer asks for the commands.
                    zapSurfing = false
                    revealPlayerControls()
                    // The left edge of the picture calls the channel list.
                    if location.x < 14, !zapListVisible { openZapList() }
                }
            }
            #endif
            .onAppear { playerWidth = geometry.size.width; revealPlayerControls() }
            .onChange(of: geometry.size.width) { _, width in playerWidth = width }
        }
        #if os(macOS) || os(tvOS)
        .task(id: playback.playingItem?.kind == .live ? library.selectedSourceID : nil) {
            if playback.playingItem?.kind == .live { await library.monitorGuide() }
        }
        .task(id: playback.playingItem?.kind == .live ? "\(playback.playingItem?.id ?? "")|\(library.selectedSourceID?.uuidString ?? "")" : nil) {
            if let item = playback.playingItem, item.kind == .live {
                library.wantProgrammes(for: [item])
            }
        }
        #endif
        .onChange(of: playback.isPlaying) { _, _ in revealPlayerControls() }
        .onChange(of: playback.opening) { _, opening in
            // The picture has come: its banner stays a moment more.
            if zapSurfing && !opening { showZapBanner() }
            revealPlayerControls()
        }
        .onChange(of: playback.playbackError) { _, _ in revealPlayerControls() }
        .onChange(of: playback.endedItemID) { _, ended in
            // An episode read to its end: the next one of the series follows (« Enchaîner les épisodes »).
            // Taken back before that, it goes on alone.
            guard let ended, ended == playback.playingItem?.id, playback.nextEpisodeEnabled,
                  !asksResume, nextEpisodeTarget != nil else { cancelNextEpisode(); return }
            startNextEpisodeCountdown()
        }
        .onChange(of: playback.nextEpisodeEnabled) { _, enabled in
            if !enabled { cancelNextEpisode() }
        }
        .onChange(of: playback.playingItem?.id) { _, item in
            cancelNextEpisode()
            dismissEarlierOffer()
            if item != nil {
                if followingEpisode { followingEpisode = false } else { offerEarlierEpisodes() }
            } else { followingEpisode = false }
            #if os(macOS) || os(tvOS)
            programmePanel = false; programmeDetails = nil; programmeSelection = nil
            #endif
            scrubbing = false; revealPlayerControls()
        }
        .onChange(of: modalOpen) { _, _ in if page == .player { revealPlayerControls() } }
        .onChange(of: voiceOverSpeaks) { _, _ in
            guard page == .player else { return }
            if zapListVisible { armZapListTimer() }
            revealPlayerControls()
        }
        #if os(tvOS)
        .onChange(of: zapSlide != .short && zapsOverPicture, initial: true) { _, judged in
            FluxPointerState.shared.zapSlide = judged ? { slidOverPicture($0) } : nil
        }
        #endif
        .onDisappear {
            #if os(tvOS)
            FluxPointerState.shared.zapSlide = nil
            #endif
            playerControlsTimer.cancel(); hoveredPlayerControls.removeAll()
            zapListTimer.cancel(); zapListVisible = false
            zapFocusRequest = nil; zapNativeFocus = nil
            playerSettings = nil; playerTracks = false; hoveredPlayerButton = nil
            zapSurfing = false; zapBanner = false; programmePanel = false
            leavePlayer()
        }
        .deskBoxed()
    }

    // MARK: Zapping: the channel list over the picture

    /// The commands leave the picture to the settings drawn above it, and to
    /// the list of channels: side by side they would overlap, and the remote
    /// would wander from one to the other.
    private var playerChromeShown: Bool {
        playerControlsVisible && playerSettings == nil && !zapListVisible && !programmePanel && !guideOverPicture
    }
    /// The guide of every channel, open above the picture: it lets the
    /// picture through, and the name of the channel and the keys of the
    /// player showed behind its own title (14/12).
    private var guideOverPicture: Bool {
        programmeGuide != nil
    }
    /// A panel above the picture: the settings or the languages. Nothing
    /// hides the commands under it, and nothing takes the remote from it.
    private var playerPanelOpen: Bool { playerSettings != nil || playerTracks || programmePanel }
    /// A panel or the list of channels: the picture is not alone, the
    /// commands neither hide nor take the remote.
    private var playerCovered: Bool { playerPanelOpen || zapListVisible }
    /// Live television only; an episode keeps its own previous and next.
    private var zapListAvailable: Bool {
        #if FLUX_CATALOG_UI_TESTING
        if fixtureZapList { return page == .player }
        #endif
        return page == .player && ((playback.playingItem?.kind == .live && series == nil) || zapEpisodes)
    }
    #if os(tvOS)
    /// The bare picture of a channel, over which Up and Down change channel.
    private var zapsOverPicture: Bool {
        page == .player && !playerControlsVisible && !playerCovered && programmeGuide == nil && !modalOpen
            && zapListAvailable && !zapEpisodes
    }
    /// The thumb slid over that picture: far enough it changes channel, as
    /// the arrows do; released too soon, the banner says which channel this
    /// is and nothing changes.
    private func slidOverPicture(_ verdict: ZapSlideMeter.Verdict) {
        guard zapsOverPicture else { return }
        guard zapSlide == .long, verdict != .short else { showZapBanner(); return }
        if FluxRemoteKeys.shared.receiveMove(verdict == .up ? .up : .down, judged: true) { return }
        dispatch(verdict == .up ? .up : .down)
    }
    #endif
    /// The episode on screen belongs to the series of the page: the list beside the picture shows
    /// its episodes, as it shows the channels of the television (David, 9/12).
    private var zapEpisodes: Bool {
        guard page == .player, series != nil, let id = playback.playingItem?.id else { return false }
        return seasons.contains { $0.episodes.contains { $0.id == id } }
    }
    private var playingSeasonNumber: Int? {
        guard let id = playback.playingItem?.id else { return nil }
        return seasons.first { $0.episodes.contains { $0.id == id } }?.number
    }
    private var zapSeasonEpisodes: [IPTVItem] {
        let number = zapSeason ?? playingSeasonNumber
        return seasons.first { $0.number == number }?.episodes ?? seasons.first?.episodes ?? []
    }
    private var zapPlayingID: String? {
        #if FLUX_CATALOG_UI_TESTING
        if fixtureZapList { return previewID }
        #endif
        return playback.playingItem?.id
    }
    /// `fromKey`: the key Chaînes of the commands opened it.
    private func openZapList(keyboard: Bool = false, fromKey: Bool = false) {
        guard zapListAvailable else { return }
        zapKeyboard = keyboard
        zapOpenedFromKey = fromKey
        zapBannerLastFocus = nil
        if zapEpisodes {
            // The bar of the episode on screen says where it stands now.
            playback.saveProgress()
            zapSeason = playingSeasonNumber
            zapFocusID = playback.playingItem?.id
            zapTabFocus = nil
        } else {
            zapFocusID = visibleSlice.item(id: playback.playingItem?.id)?.id ?? visible.first?.id
        }
        playerControlsTimer.cancel()
        zapListVisible = true
        armZapListTimer()
        #if os(tvOS)
        // The remote lands on the channel being watched.
        requestZapFocus(zapFocusID)
        #endif
    }
    #if os(tvOS)
    /// Asks the remote for a row of the list, until that row has it. Its row
    /// may be far down a list that has just been built, and a list rebuilt
    /// under the remote has it on the first row the system finds, and
    /// scrolls back there: the list is brought to the awaited row, which is
    /// asked again while the list settles.
    private func requestZapFocus(_ id: String?) {
        zapFocusRequest = id
        guard let id else { return }
        zapRemote.requestTask = Task { @MainActor in
            for beat in 0..<40 {
                // Retry a declined binding only after the rail has had time to settle.
                await claimZapFocus(id, retry: beat > 0 && beat.isMultiple(of: 4))
                do { try await Task.sleep(nanoseconds: 100_000_000) } catch { return }
                guard !Task.isCancelled, zapListVisible, zapFocusRequest == id else { return }
                // It had the remote all along, and will not say so again.
                if beat > 0, zapNativeFocus == id { zapFocusRequest = nil; return }
                // A lazy list knows a row it has not built yet by the
                // identity of its channel, not by the name given to the row.
                // The list is brought to the awaited row for a few beats
                // only: a list that is kept being brought to the same row
                // never stands still, and the engine does not walk a rail
                // that is always scrolling.
                if beat < 6 { scrolls.channels?.scrollTo(id, anchor: .center) }
            }
            // It never came: the remote stays where the system put it.
            zapFocusRequest = nil
            if let row = zapNativeFocus { zapFocusID = row }
        }
    }
    /// One request. What the system declined still reads as granted in the
    /// binding: it is emptied first, so that the request is made anew. A
    /// binding that already asks for the row is not asked anew at every
    /// beat: the row takes it when it is built, and a request made anew
    /// empties the focus while the engine walks, which stops the rail from
    /// answering the remote.
    private func claimZapFocus(_ id: String, retry: Bool = false) async {
        await Task.yield()
        guard !Task.isCancelled, zapListVisible, !modalOpen, zapFocusRequest == id, zapNativeFocus != id else { return }
        let asked = "zap-\(id)"
        guard retry || nativeFocus.wrappedValue != asked else { return }
        systemFocus = nil
        await Task.yield()
        guard !Task.isCancelled, zapListVisible, !modalOpen, zapFocusRequest == id, zapNativeFocus != id else { return }
        systemFocus = asked
    }
    /// A row says that it has the remote, or that it lost it: the channel
    /// under the remote is the one OK will show. While a row is awaited, the
    /// one the system falls back on is not a choice.
    private func zapRowFocused(_ id: String, _ focused: Bool) {
        guard zapListVisible else { return }
        guard focused else { if zapNativeFocus == id { zapNativeFocus = nil }; return }
        zapNativeFocus = id
        if let awaited = zapFocusRequest, awaited != id { return }
        zapFocusRequest = nil
        zapFocusID = id
        armZapListTimer()
    }
    #endif
    /// The picture returns as the list found it: its commands on the key
    /// that opened the list, or nothing over it.
    private func closeZapList() {
        zapListTimer.cancel()
        zapFocusRequest = nil
        zapNativeFocus = nil
        zapTabFocus = nil
        zapBannerLastFocus = nil
        guard zapListVisible else { return }
        zapListVisible = false
        guard page == .player else { return }
        if zapOpenedFromKey { revealPlayerControls(on: "zap-list"); return }
        hidePlayerControls()
        // A stream that is opening or has failed keeps its commands on screen.
        if playerControlsVisible { revealPlayerControls(focus: true) }
    }
    #if os(tvOS)
    /// The stream takes the remote back where a message found it: in the
    /// list of channels, on its commands or on the picture. Its panels keep
    /// their own place.
    private func restorePlayerFocus() {
        let key = focusID
        Task { @MainActor in
            await Task.yield()
            guard page == .player, !deskCovered else { return }
            if playerTracks, playerChromeShown { focusPlayerTracks(preferred: key); return }
            guard !playerPanelOpen else { return }
            if zapListVisible { requestZapFocus(zapFocusID) }
            else if playerControlsVisible {
                let id = key.flatMap { playerBarIDs.contains($0) || $0 == "player-back" ? $0 : nil } ?? "playpause"
                holdRemote(on: id) { page == .player && playerControlsVisible && !deskCovered && !playerPanelOpen }
            }
            else { focusPicture() }
        }
    }
    #endif
    /// The list leaves by itself when nothing is done with it.
    private func armZapListTimer(seconds: UInt64 = 12) {
        // VoiceOver reads it without a press of the remote that would tell.
        guard !voiceOverEnabled, zapListVisible else { zapListTimer.cancel(); return }
        zapListTimer.arm(after: patient(seconds * 1_000_000_000)) {
            guard page == .player, zapListVisible, !voiceOverEnabled else { return }
            // Nothing moves under a message until it is acknowledged.
            if library.alertMessage != nil { armZapListTimer(seconds: seconds); return }
            closeZapList()
        }
    }
    private func zap(to item: IPTVItem) {
        zapFocusID = item.id
        // A list called from the bare picture leaves it bare.
        if !zapOpenedFromKey { zapSurfing = true }
        if item.id != playback.playingItem?.id { playItem(item) }
        armZapListTimer()
    }
    /// "Toutes les chaînes" comes before the first category, and the cycle wraps.
    private func cycleZapCategory(_ delta: Int) {
        let names = groups
        guard !names.isEmpty else { return }
        let count = names.count + 1
        let current = group.flatMap { names.firstIndex(of: $0) }.map { $0 + 1 } ?? 0
        let next = ((current + delta) % count + count) % count
        if next == 0 { group = nil; clearPreview(); resetCatalogWindow() }
        else { selectLiveGroup(names[next - 1]) }
        zapFocusID = visibleSlice.item(id: playback.playingItem?.id)?.id ?? visible.first?.id
        #if os(tvOS)
        // The rows of the other category replace these under the remote.
        zapTurn &+= 1
        requestZapFocus(zapFocusID)
        #endif
        armZapListTimer()
    }
    private func handleZapList(_ action: RemoteAction) {
        zapKeyboard = true
        if zapEpisodes {
            let episodes = zapSeasonEpisodes
            switch action {
            case .up, .down:
                let index = episodes.firstIndex { $0.id == zapFocusID } ?? episodes.firstIndex { $0.id == playback.playingItem?.id } ?? 0
                let next = min(max(0, index + (action == .down ? 1 : -1)), max(0, episodes.count - 1))
                let target = episodes.indices.contains(next) ? episodes[next].id : nil
                #if os(tvOS)
                // At an end of the list the remote is there already: awaited for
                // nothing, its row would call it back from where it goes next.
                if target == zapFocusID, target == zapNativeFocus { break }
                #endif
                zapFocusID = target
                #if os(tvOS)
                requestZapFocus(zapFocusID)
                #endif
            case .left: cycleZapSeason(-1)
            case .right: cycleZapSeason(1)
            case .select, .playPause:
                #if os(tvOS)
                // OK on a season tab of the banner enters its episodes; OK on
                // a card plays the episode under the remote.
                if let number = zapTabFocus {
                    selectZapSeason(number)
                    break
                }
                #endif
                if let episode = episodes.first(where: { $0.id == zapFocusID }) { zapEpisode(episode) }
            case .back, .home: closeZapList(); return
            default: break
            }
            armZapListTimer()
            return
        }
        switch action {
        case .up, .down:
            let current = zapFocusID ?? playback.playingItem?.id
            let target = visibleSlice.adjacent(to: current, offset: action == .down ? 1 : -1)
                ?? visibleSlice.item(id: current) ?? visible.first
            #if os(tvOS)
            if target?.id == zapFocusID, target?.id == zapNativeFocus { break }
            #endif
            zapFocusID = target?.id
            #if os(tvOS)
            // The row under the remote is the one that shows itself.
            zapTurn &+= 1
            requestZapFocus(zapFocusID)
            #endif
        case .left: cycleZapCategory(-1)
        case .right: cycleZapCategory(1)
        case .select, .playPause:
            if let item = visibleSlice.item(id: zapFocusID) { zap(to: item) }
        case .back, .home: closeZapList(); return
        default: break
        }
        armZapListTimer()
    }

    @ViewBuilder private var zapList: some View {
        if zapEpisodes {
            #if os(tvOS)
            // The episodes of a series on a television stand at the foot of
            // the picture, as the seasons and the episodes of their fiche
            // (R3, David, 11/12); the list beside the picture is the Mac's.
            episodeBanner
            #else
            episodeDrawer
            #endif
        } else {
            channelDrawer
        }
    }
    /// Where the list stands over the picture: at its side, except the banner
    /// of the episodes of a series on a television, at its foot.
    private var zapListAlignment: Alignment {
        #if os(tvOS)
        if zapEpisodes { return .bottom }
        #endif
        return .leading
    }
    private var zapListTransition: AnyTransition {
        #if os(tvOS)
        if zapEpisodes { return .move(edge: .bottom).combined(with: .opacity) }
        #endif
        return .move(edge: .leading).combined(with: .opacity)
    }
    private func cycleZapSeason(_ delta: Int) {
        let numbers = seasons.map(\.number)
        guard numbers.count > 1 else { return }
        let current = numbers.firstIndex(of: zapSeason ?? playingSeasonNumber ?? numbers[0]) ?? 0
        zapSeason = numbers[(current + delta + numbers.count) % numbers.count]
        let episodes = zapSeasonEpisodes
        zapFocusID = episodes.first { $0.id == playback.playingItem?.id }?.id ?? episodes.first?.id
        #if os(tvOS)
        requestZapFocus(zapFocusID)
        #endif
        armZapListTimer()
    }
    private func zapEpisode(_ episode: IPTVItem) {
        closeZapList()
        guard episode.id != playback.playingItem?.id else { return }
        guard let today = episodeOfToday(episode) else { return }
        playItem(today)
    }
    private func seasonTitle(_ number: Int) -> String {
        number == 0 ? InterfaceLanguage.text("Spéciaux") : InterfaceLanguage.format("Saison %@", String(number))
    }
    /// The episodes of a season, beside the picture, as the channels of the television.
    private var episodeDrawer: some View {
        let playingID = playback.playingItem?.id
        let episodes = zapSeasonEpisodes
        let number = zapSeason ?? playingSeasonNumber ?? seasons.first?.number ?? 1
        return VStack(alignment: .leading, spacing: Desk.pt(10)) {
            HStack(spacing: Desk.pt(6)) {
                if seasons.count > 1 {
                    zapHeaderButton("chevron.left", title: seasonTitle(seasons[((seasons.firstIndex { $0.number == number } ?? 0) - 1 + seasons.count) % seasons.count].number)) { cycleZapSeason(-1) }
                }
                VStack(spacing: 2) {
                    Text(verbatim: seasonTitle(number)).font(Desk.font(.headline)).lineLimit(1)
                    Text(verbatim: series?.name ?? "").font(Desk.font(.caption)).foregroundStyle(.secondary).lineLimit(1)
                }.frame(maxWidth: .infinity)
                if seasons.count > 1 {
                    zapHeaderButton("chevron.right", title: seasonTitle(seasons[((seasons.firstIndex { $0.number == number } ?? 0) + 1) % seasons.count].number)) { cycleZapSeason(1) }
                }
                #if !os(tvOS)
                zapHeaderButton("xmark", title: "Fermer la liste des épisodes") { closeZapList() }
                #endif
            }
            ScrollViewReader { reader in
                let _ = (scrolls.channels = reader)
                ScrollView {
                    LazyVStack(spacing: Desk.pt(6)) {
                        ForEach(episodes) { episode in
                            episodeRow(episode, playing: episode.id == playingID,
                                       first: episode.id == episodes.first?.id, last: episode.id == episodes.last?.id)
                        }
                    }.padding(.horizontal, Desk.pt(18)).padding(.vertical, Desk.pt(6))
                }
                .id("season-\(number)")
                .onAppear { if let anchor = zapFocusID ?? playingID { reader.scrollTo("zap-\(anchor)", anchor: .center) } }
                #if !os(tvOS)
                .onChange(of: zapFocusID) { _, id in
                    guard zapKeyboard, let id else { return }
                    withAnimation(reduceMotion ? nil : .easeOut(duration: 0.16)) { reader.scrollTo("zap-\(id)", anchor: .center) }
                }
                #endif
            }
        }
        .padding(Desk.pt(12)).frame(width: Desk.pt(460))
        .frame(maxHeight: .infinity)
        .fluxThemedMedia(radius: Desk.pt(28))
        .padding(playerChromeInset)
        #if !os(tvOS)
        .onHover { inside in armZapListTimer(seconds: inside ? 12 : 2) }
        #endif
        .accessibilityElement(children: .contain)
        .accessibilityLabel(InterfaceLanguage.text("Liste des épisodes"))
    }
    private func episodeRow(_ episode: IPTVItem, playing: Bool, first: Bool, last: Bool) -> some View {
        let highlighted = zapFocusID == episode.id
        let entry = playback.history.entries[episode.id]
        let seen = entry?.completed == true
        let number = episode.episodeNumber ?? ((zapSeasonEpisodes.firstIndex { $0.id == episode.id } ?? 0) + 1)
        return Button { zapEpisode(episode) } label: {
            HStack(spacing: Desk.pt(10)) {
                Text(verbatim: "E\(number)").font(Desk.font(.callout, .bold).monospacedDigit())
                    .foregroundStyle(themeAccent).frame(minWidth: Desk.pt(38), alignment: .leading)
                VStack(alignment: .leading, spacing: Desk.pt(4)) {
                    Text(verbatim: episode.name).font(Desk.font(.callout, .semibold)).lineLimit(1)
                    if let entry, entry.resumable { ProgressView(value: entry.fraction).tint(themeAccent).frame(height: 3) }
                }
                Spacer(minLength: Desk.pt(4))
                if playing { Image(systemName: "play.fill").font(Desk.font(.caption2)).foregroundStyle(themeAccent) }
                if seen {
                    Text(verbatim: "✓ " + InterfaceLanguage.text("Vu")).font(Desk.font(.caption, .bold))
                        .padding(.horizontal, Desk.pt(7)).padding(.vertical, Desk.pt(3))
                        .background(.green.opacity(0.28), in: Capsule())
                }
            }
            .padding(.horizontal, Desk.pt(12)).padding(.vertical, Desk.pt(10))
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(highlighted ? AnyShapeStyle(.white.opacity(0.22)) : AnyShapeStyle(.white.opacity(0.07)),
                        in: RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous))
            .overlay {
                if highlighted { RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous).stroke(themeAccent, lineWidth: 2) }
            }
            .scaleEffect(highlighted ? 1.02 : 1)
            #if os(tvOS)
            .background(DeskFocusReport { zapRowFocused(episode.id, $0) })
            #endif
        }
        .buttonStyle(FluxBareButtonStyle())
        .id("zap-\(episode.id)")
        .zIndex(highlighted ? 1 : 0)
        .animation(stillMotion ? nil : .spring(response: 0.24, dampingFraction: 0.82), value: highlighted)
        // « Marquer comme vu » / « Marquer comme non vu » (David, 9/12): held OK, right click, long press.
        .contextMenu {
            Button { playback.setWatched(episode.id, !seen) } label: {
                Label(InterfaceLanguage.text(seen ? "Marquer comme non vu" : "Marquer comme vu"),
                      systemImage: seen ? "checkmark.circle" : "checkmark.circle.fill")
            }
        }
        #if os(tvOS)
        .focused(nativeFocus, equals: "zap-\(episode.id)")
        .onAppear { if zapFocusRequest == episode.id { Task { @MainActor in await claimZapFocus(episode.id) } } }
        .onMoveCommand { direction in
            if FluxRemoteKeys.shared.receiveMove(direction) { return }
            switch direction {
            case .left: cycleZapSeason(-1)
            case .right: cycleZapSeason(1)
            default: armZapListTimer()
            }
        }
        #else
        .onHover { inside in
            if inside { zapKeyboard = false; zapFocusID = episode.id; armZapListTimer() }
        }
        #endif
        .accessibilityLabel(Text(verbatim: "E\(number), \(episode.name)"))
        .accessibilityValue(Text(verbatim: [playing ? InterfaceLanguage.text("En cours") : nil, seen ? InterfaceLanguage.text("Vu") : nil].compactMap { $0 }.joined(separator: ", ")))
    }

    #if os(tvOS)
    // MARK: The banner of the episodes at the foot of the picture
    //
    // The episodes of the series being watched stand where the seasons and
    // the episodes of their fiche stand: the seasons in a line of tabs, the
    // episodes of the season in a rail of cards, the one being watched marked
    // over its picture (R3, David, 11/12). The remote walks the banner as it
    // walks the rail of the fiche: Up and Down change line, Left and Right
    // move along it, and moving along the seasons shows the episodes of each
    // at once; OK on a season enters its episodes, OK on a card plays it.

    /// The episode the banner lands on when the remote enters its rail, or
    /// that OK on a season selects there: the one being watched, else the one
    /// to go on with, else the first.
    private var zapBannerSelectedID: String? {
        let episodes = zapSeasonEpisodes
        return episodes.first { $0.id == playback.playingItem?.id }?.id
            ?? playback.history.episodeToResume(among: episodes.map(\.id))
            ?? episodes.first?.id
    }
    /// The banner shows the season of the tab under the remote: its episodes
    /// replace the rail at once, as on the fiche of the series. The remote
    /// stays on the tab; OK on it enters the episodes.
    private func previewZapSeason(_ number: Int) {
        guard seasons.contains(where: { $0.number == number }), zapSeason != number else { return }
        zapSeason = number
        zapFocusID = zapBannerSelectedID
        armZapListTimer()
    }
    /// OK on a season: its episodes, on the one selected there.
    private func selectZapSeason(_ number: Int) {
        previewZapSeason(number)
        guard zapListVisible, zapEpisodes else { return }
        if let id = zapBannerSelectedID {
            zapFocusID = id
            requestZapFocus(id)
        }
    }
    /// A tab says that it has the remote, or that it lost it.
    private func zapTabReport(_ number: Int, _ focused: Bool) {
        if focused {
            zapTabFocus = number
            armZapListTimer()
        } else if zapTabFocus == number {
            zapTabFocus = nil
        }
    }
    /// The remote enters a line of the banner on what the banner shows, not
    /// on the nearest control, as the fiche of the series does; a request in
    /// course is left to it. Moving along the seasons shows each one's
    /// episodes at once. True when the move was the banner's own. The relay
    /// of the screen hears every move in order: `old` is the one before it.
    private func bannerFocusMoved(to value: String?) -> Bool {
        let old = zapBannerLastFocus
        zapBannerLastFocus = value
        guard zapListVisible, zapEpisodes, let value else { return false }
        if value.hasPrefix("zap-season-") {
            // Only a move that came from within the banner is the remote's
            // own: while the banner settles, the system may rest a tab that
            // nothing chose, and that tab must not change what is shown.
            guard old?.hasPrefix("zap-") == true else { return false }
            if old?.hasPrefix("zap-season-") != true, zapFocusRequest == nil {
                let shown = zapSeason ?? playingSeasonNumber ?? seasons.first?.number ?? 1
                let wanted = "zap-season-\(shown)"
                if wanted != value {
                    systemFocus = wanted
                    return true
                }
            }
            if let number = Int(value.dropFirst("zap-season-".count)) { previewZapSeason(number) }
            return false
        }
        // A card of the rail keeps whatever move the engine made: the banner
        // stands its lines one above the other and the system lands the
        // remote where the geometry puts it, as the rail of the fiche does.
        return false
    }
    /// The banner of the episodes: the seasons in a line of tabs, the
    /// episodes of the season in a rail of cards, at the foot of the picture.
    private var episodeBanner: some View {
        return VStack(alignment: .leading, spacing: 0) {
            if seasons.count > 1 {
                bannerSeasonTabs
                    .frame(height: Desk.tv(46) + 2 * EpisodeFacts.inset)
                    .deskFocusSection()
            }
            bannerRail
                .frame(height: EpisodeFacts.width * 9 / 16 + Desk.tv(70) + 2 * EpisodeFacts.inset)
                .deskFocusSection()
        }
        .frame(maxWidth: .infinity)
        .fluxThemedMedia(radius: Desk.pt(28))
        .padding(.horizontal, playerChromeInset)
        .padding(.bottom, playerChromeInset)
    }
    private var bannerSeasonTabs: some View {
        ScrollViewReader { reader in
            let _ = (scrolls.seasons = reader)
            ScrollView(.horizontal) {
                LazyHStack(spacing: Desk.tv(10)) {
                    ForEach(seasons) { season in bannerSeasonTab(season) }
                }
                .padding(.horizontal, Desk.tv(18))
                .padding(.vertical, EpisodeFacts.inset)
            }
            .onAppear {
                let shown = zapSeason ?? playingSeasonNumber ?? seasons.first?.number ?? 1
                // A lazy line knows a tab it has not built yet by the number
                // of its season, not by the name given to its view.
                reader.scrollTo(shown, anchor: .center)
                reader.scrollTo("zap-season-\(shown)", anchor: .center)
            }
            .onChange(of: zapSeason ?? playingSeasonNumber) { _, shown in
                guard let shown else { return }
                withAnimation(reduceMotion ? nil : .easeOut(duration: 0.18)) {
                    reader.scrollTo(shown, anchor: .center)
                    reader.scrollTo("zap-season-\(shown)", anchor: .center)
                }
            }
        }
    }
    private func bannerSeasonTab(_ season: IPTVSeason) -> some View {
        let id = "zap-season-\(season.number)"
        let shown = (zapSeason ?? playingSeasonNumber ?? seasons.first?.number) == season.number
        // How much of the season was watched: a tick when all of it was.
        let seen = season.episodes.filter { playback.history.entries[$0.id]?.completed == true }.count
        let whole = !season.episodes.isEmpty && seen == season.episodes.count
        return Button { selectZapSeason(season.number) } label: {
            FluxFocused(logical: false) { focused in
            HStack(spacing: Desk.tv(10)) {
                bannerSeasonCover(season)
                Text(verbatim: seasonTitle(season.number)).font(.system(size: Desk.tv(24), weight: shown || focused ? .semibold : .medium)).lineLimit(1)
                if whole {
                    Image(systemName: "checkmark.circle.fill").font(.system(size: Desk.tv(20), weight: .bold))
                        .foregroundStyle(EpisodeFacts.tint)
                } else if !season.episodes.isEmpty {
                    // The number of its episodes, as a count and not as a part of its name.
                    Text(verbatim: seen > 0 ? "\(seen)/\(season.episodes.count)" : "\(season.episodes.count)")
                        .font(.system(size: Desk.tv(18), weight: .semibold).monospacedDigit())
                        .padding(.horizontal, Desk.tv(9)).frame(height: Desk.tv(26))
                        .background(focused ? AnyShapeStyle(FluxSelectionStyle(part: .ink, strength: 0.16)) : AnyShapeStyle(Color.white.opacity(0.12)), in: Capsule())
                        .foregroundStyle(FluxSelection.ink(focused, otherwise: Color.white.opacity(0.78)))
                }
            }
            .padding(.leading, Desk.tv(20)).padding(.trailing, Desk.tv(season.episodes.isEmpty ? 20 : 12))
            .frame(height: Desk.tv(46))
            .foregroundStyle(FluxSelection.ink(focused, otherwise: Color.white.opacity(shown ? 1 : 0.86)))
            .background(FluxSelection.fill(focused, otherwise: shown ? EpisodeFacts.tint.opacity(0.30) : Color.white.opacity(0.08)), in: Capsule())
            .overlay(Capsule().strokeBorder(shown && !focused ? EpisodeFacts.tint.opacity(0.75) : .clear, lineWidth: Desk.tv(2)).allowsHitTesting(false))
            }
            .background(DeskFocusReport { zapTabReport(season.number, $0) })
            .contentShape(Capsule())
        }
        // The highlight of tvOS grows a control over its neighbours: a tab
        // lights itself, and stays where it stands.
        .buttonStyle(FluxBareButtonStyle())
        .focusEffectDisabled()
        .fluxPointerTarget(id, nativeFocus, quiet: true)
        .focused(nativeFocus, equals: id)
        .id(id)
        .accessibilityIdentifier(id)
        .accessibilityLabel("\(seasonTitle(season.number)), \(season.episodes.count) épisodes")
        .accessibilityValue(shown ? "Sélectionnée" : "")
    }
    /// The season's own picture at the head of its tab (lot D, mission 0.9.64
    /// — « ce que le fournisseur donne, côté Apple »): the banner's shelf of
    /// the seasons shows it when the provider gives one. The jacket that
    /// flies to the fiche keeps the series' own picture — no jacket changes
    /// image during its flight.
    @ViewBuilder
    private func bannerSeasonCover(_ season: IPTVSeason) -> some View {
        if let cover = season.coverURL {
            ArtworkView(url: cover, fit: false) {
                RoundedRectangle(cornerRadius: Desk.tv(5), style: .continuous).fill(EpisodeFacts.tint.opacity(0.30))
            }
            .frame(width: Desk.tv(23), height: Desk.tv(34))
            .clipShape(RoundedRectangle(cornerRadius: Desk.tv(5), style: .continuous))
        }
    }
    private var bannerRail: some View {
        let anchor = zapFocusID ?? playback.playingItem?.id
        return ScrollViewReader { reader in
            let _ = (scrolls.channels = reader)
            ScrollView(.horizontal) {
                LazyHStack(alignment: .top, spacing: Desk.tv(18)) {
                    ForEach(zapSeasonEpisodes) { episode in bannerEpisodeCard(episode) }
                }
                .padding(.horizontal, Desk.tv(18))
                .padding(.vertical, EpisodeFacts.inset)
            }
            // Another season is another rail, from its top: one that kept the
            // place of the last would show nothing where the new one is shorter.
            .id("zap-season-\(zapSeason ?? playingSeasonNumber ?? seasons.first?.number ?? 1)")
            .onAppear { if let anchor { reader.scrollTo(anchor, anchor: .center); reader.scrollTo("zap-\(anchor)", anchor: .center) } }
        }
    }
    private func bannerEpisodeCard(_ episode: IPTVItem) -> some View {
        let id = "zap-\(episode.id)"
        let playing = episode.id == playback.playingItem?.id
        let entry = playback.history.entries[episode.id]
        let number = EpisodeFacts.number(episode, in: zapSeasonEpisodes)
        // The card reads the focus of the system itself.
        return EpisodeRailCard(episode: episode, series: series ?? episode, number: number,
                               history: entry, selected: playing, focused: false, tint: EpisodeFacts.tint) {
            zapEpisode(episode)
        }
        .modifier(RaisedUnderRemote { zapRowFocused(episode.id, $0) })
        .focused(nativeFocus, equals: id)
        .focusEffectDisabled()
        .fluxPointerTarget(id, nativeFocus, quiet: true)
        .id(id)
        .onAppear { if zapFocusRequest == episode.id { Task { @MainActor in await claimZapFocus(episode.id) } } }
        .accessibilityIdentifier("zap-episode-\(episode.id)")
        .accessibilityLabel(Text(verbatim: "E\(number), \(episode.name)"))
        .accessibilityValue(Text(verbatim: [playing ? InterfaceLanguage.text("En cours") : nil, entry?.completed == true ? InterfaceLanguage.text("Vu") : nil].compactMap { $0 }.joined(separator: ", ")))
        .accessibilityHint("Lire cet épisode.")
    }
    #endif

    private var channelDrawer: some View {
        let playingID = zapPlayingID
        #if os(tvOS)
        let _ = zapTurn
        #endif
        let anchor = zapFocusID ?? playingID
        // The remote turns the pages by sixty; a pointer and a finger scroll,
        // and stopped at the sixtieth channel.
        #if os(tvOS)
        let size = 60
        #else
        let size = max(1, visibleSlice.items.count)
        #endif
        let pageIndex = anchor.flatMap { visibleSlice.page(for: $0, size: size) } ?? 0
        let window = visibleSlice.window(page: pageIndex, size: size)
        return VStack(alignment: .leading, spacing: Desk.pt(10)) {
            HStack(spacing: Desk.pt(6)) {
                zapHeaderButton("chevron.left", title: "Catégorie précédente") { cycleZapCategory(-1) }
                VStack(spacing: 2) {
                    Text(group ?? library.selectedPreset.map(presetName) ?? InterfaceLanguage.text("Toutes les chaînes")).font(Desk.font(.headline)).lineLimit(1)
                    Text(countLabel(visible.count, "chaîne", "chaînes")).font(Desk.font(.caption)).foregroundStyle(.secondary)
                }.frame(maxWidth: .infinity)
                zapHeaderButton("chevron.right", title: "Catégorie suivante") { cycleZapCategory(1) }
                #if !os(tvOS)
                zapHeaderButton("xmark", title: "Fermer la liste des chaînes") { closeZapList() }
                #endif
            }
            // Whole rows only, as the tiles and the sleeves: the list took
            // all the height, and the row at its foot was cut in its middle,
            // against the keys that close the panel ("que tout soit rangé
            // parfaitement bien à sa place", David, 2/12). The row under the
            // remote grows: the list keeps at its sides what it gains, where
            // the edge of the panel cut it.
            GeometryReader { geometry in
                let gap = Desk.pt(6), edge = Desk.pt(6)
                let pitch = LiveTVChannelRow.height + gap
                let rows = max(1, floor((geometry.size.height - 2 * edge + gap) / pitch))
                ScrollViewReader { reader in
                    let _ = (scrolls.channels = reader)
                    ScrollView {
                        LazyVStack(spacing: gap) {
                            ForEach(window) { item in
                                zapRow(item, playing: item.id == playingID,
                                       first: item.id == window.first?.id, last: item.id == window.last?.id)
                            }
                        }.padding(.horizontal, Desk.pt(18)).padding(.vertical, edge)
                    }
                    // Another category or another sixty channels is another list,
                    // from its top: one that kept the place of the last would
                    // show nothing where the new one is shorter.
                    .id("\(group ?? "")|\(pageIndex)")
                    // A lazy list knows a row it has not built yet by the identity
                    // of its channel, not by the name given to the row.
                    .onAppear { if let anchor { reader.scrollTo(anchor, anchor: .center); reader.scrollTo("zap-\(anchor)", anchor: .center) } }
                    #if !os(tvOS)
                    .onChange(of: zapFocusID) { _, id in
                        // A pointer never moves the list under itself.
                        guard zapKeyboard, let id else { return }
                        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.16)) { reader.scrollTo(id, anchor: .center); reader.scrollTo("zap-\(id)", anchor: .center) }
                    }
                    #endif
                }
                .frame(width: geometry.size.width, height: min(geometry.size.height, rows * pitch - gap + 2 * edge), alignment: .top)
                .clipped()
            }
            Text(LocalizedStringKey(zapHint))
                .font(Desk.font(.caption2)).foregroundStyle(.white.opacity(0.6))
                .multilineTextAlignment(.center).frame(maxWidth: .infinity)
        }
        .padding(Desk.pt(12)).frame(width: Desk.pt(460))
        .frame(maxHeight: .infinity)
        .fluxThemedMedia(radius: Desk.pt(28))
        .padding(playerChromeInset)
        #if !os(tvOS)
        // A drawer: it stays under the pointer and retracts soon after it.
        .onHover { inside in armZapListTimer(seconds: inside ? 12 : 2) }
        #endif
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Liste des chaînes")
    }
    private var zapHint: String {
        #if os(tvOS)
        // Two lines by design: one would break after a separator.
        "Haut, bas : choisir  ·  OK : regarder\nGauche, droite : catégorie  ·  Retour : fermer"
        #else
        "↑ ↓ choisir  ·  Entrée regarder  ·  ← → catégorie  ·  Échap fermer"
        #endif
    }

    private func countLabel(_ count: Int, _ one: String, _ many: String) -> String {
        InterfaceLanguage.format("%@ " + (count == 1 ? one : many), String(count))
    }
    private func presetName(_ preset: FavoritePreset) -> String {
        preset.isDefault ? InterfaceLanguage.text(preset.name) : preset.name
    }

    @ViewBuilder private func zapHeaderButton(_ symbol: String, title: String, action: @escaping () -> Void) -> some View {
        let glyph = Image(systemName: symbol).font(Desk.system(13, .bold))
            .frame(width: Desk.pt(32), height: Desk.pt(32))
            .background(.white.opacity(0.12), in: Circle())
        #if os(tvOS)
        // Left and Right of the remote change the category from any row:
        // these are signs of it, and the remote never leaves the channels.
        glyph.foregroundStyle(.white.opacity(0.75)).accessibilityHidden(true)
        #else
        Button(action: action) { glyph.contentShape(Circle()) }
            .buttonStyle(FluxBareButtonStyle()).foregroundStyle(.white)
            .accessibilityLabel(LocalizedStringKey(title)).fluxHelp(title)
        #endif
    }

    #if os(tvOS)
    /// The remote walks the rows by itself. At an end of the sixty that are
    /// built, the list turns its page and the next channel takes the remote.
    private func zapWalk(_ delta: Int, from item: IPTVItem, atEnd: Bool) {
        zapFocusRequest = nil
        guard atEnd, let target = visibleSlice.adjacent(to: item.id, offset: delta) else { return }
        zapFocusID = target.id
        zapTurn &+= 1
        requestZapFocus(target.id)
        armZapListTimer()
    }
    #endif

    /// What a row of the channels over the picture is drawn from.
    private struct ZapRowKey: Equatable {
        let item: IPTVItem
        let number: Int
        let favorite: Bool
        let playing: Bool
        /// At an end of the rows that are built: the next press turns the page.
        let first: Bool
        let last: Bool
        /// Under the pointer or the keyboard. On a television the row reads the focus itself.
        let lit: Bool
        let theme: VideoClubTheme
    }
    private func zapRow(_ item: IPTVItem, playing: Bool, first: Bool, last: Bool) -> some View {
        #if os(tvOS)
        let lit = false
        #else
        let lit = zapFocusID == item.id
        #endif
        let key = ZapRowKey(item: item, number: (visibleSlice.index(of: item.id) ?? 0) + 1, favorite: library.isFavorite(item),
                            playing: playing, first: first, last: last, lit: lit, theme: theme)
        return FluxStable(key) { zapRowBody(key) }.equatable()
            .id("zap-\(item.id)")
            .zIndex(lit ? 1 : 0)
    }
    private func zapRowBody(_ key: ZapRowKey) -> some View {
        let item = key.item, playing = key.playing
        return Button { zap(to: item) } label: {
            FluxFocused(logical: key.lit) { lit in
                LiveTVChannelRow(item: item, number: key.number, favorite: key.favorite, highlighted: lit, accent: themeAccent)
                    .overlay(alignment: .trailing) {
                        if playing {
                            Image(systemName: "play.fill").font(Desk.font(.caption2)).foregroundStyle(themeAccent)
                                .padding(Desk.pt(6)).background(.black.opacity(0.55), in: Circle()).padding(.trailing, Desk.pt(34))
                        }
                    }
                    .animation(stillMotion ? nil : .spring(response: 0.24, dampingFraction: 0.82), value: lit)
            }
            #if os(tvOS)
            .background(DeskFocusReport { zapRowFocused(item.id, $0) })
            #endif
        }
        .buttonStyle(FluxBareButtonStyle())
        #if os(tvOS)
        // The remote walks the list; Left and Right, which lead nowhere in
        // it, change the category.
        .focused(nativeFocus, equals: "zap-\(item.id)")
        .onAppear { if zapFocusRequest == item.id { Task { @MainActor in await claimZapFocus(item.id) } } }
        .onMoveCommand { direction in
            if FluxRemoteKeys.shared.receiveMove(direction) { return }
            switch direction {
            case .left: cycleZapCategory(-1)
            case .right: cycleZapCategory(1)
            case .up: zapWalk(-1, from: item, atEnd: key.first)
            case .down: zapWalk(1, from: item, atEnd: key.last)
            @unknown default: break
            }
        }
        #else
        .onHover { inside in
            if inside { zapKeyboard = false; zapFocusID = item.id; armZapListTimer() }
        }
        #endif
        .accessibilityLabel(item.name).accessibilityValue(playing ? "En cours" : "")
        .accessibilityIdentifier("zap-channel-\(item.id)")
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "zap-channel-\(item.id)").allowsHitTesting(false))
        #endif
    }

    private var playerControlsVisible: Bool {
        if voiceOverEnabled { return true }
        // At natural end the engine may already be paused. Keep the next
        // episode card and its remote actions clear of the transport bar.
        if nextEpisodeCountdown != nil { return false }
        if cinemaControls { return true }
        // A stream that opens, waits or fails keeps its commands on screen,
        // but not while the channels are walked: the banner says it then.
        return !zapSurfing && (playback.opening || !playback.isPlaying || playback.playbackError != nil)
    }
    /// The banner stands alone at the foot of the bare picture: when the
    /// channel has just changed, and for as long as it opens or fails.
    private var liveBannerShown: Bool {
        guard !playerChromeShown, !playerCovered, !guideOverPicture, series == nil, playback.playingItem?.kind == .live else { return false }
        if zapSurfing { return zapBanner || playback.opening || playback.playbackError != nil }
        return zapBanner && playback.playbackError == nil
    }
    private var narrowPlayer: Bool { playerWidth < 520 }
    /// The keys leave their names out where the bar with them does not fit:
    /// a phone, an iPad held upright, a small window.
    private var compactBar: Bool {
        #if os(tvOS)
        false
        #else
        narrowPlayer || playerWidth < namedBarWidth + 2 * (Desk.pt(16) + playerChromeInset)
        #endif
    }
    private var playerChromeInset: CGFloat {
        // What is written over the picture keeps the margin of a television.
        return narrowPlayer ? 10 : Desk.tv(34)
    }
    /// Keys of the bar, by group: the channels, the transport, the options.
    private var playerBarGroups: [[String]] {
        let item = playback.playingItem
        var groups: [[String]] = []
        if item?.kind == .live {
            // "guide tv le bouton je le verrai bien dans la barre a coté
            // liste des chaines" (David, 14/12/2026).
            if series == nil && !narrowPlayer { groups.append(["zap-list", "guide-tv"]) }
            if playback.seekable {
                groups.append(["previous", "rewind", "playpause", "live-edge", "next"])
            } else {
                groups.append(["previous", "playpause", "next"])
            }
        } else if series != nil && !narrowPlayer {
            if zapEpisodes { groups.append(["zap-list"]) }
            groups.append(["previous", "rewind", "playpause", "forward", "next"])
        } else {
            // A film has no neighbour worth a key: the catalogue is one Back away.
            groups.append(["rewind", "playpause", "forward"])
        }
        var options: [String] = []
        if item != nil && !narrowPlayer { options.append("favorite-toggle") }
        options.append(PlayerTracks.buttonID)
        options.append("engine")
        #if !os(tvOS)
        options.append("mute")
        #endif
        groups.append(options)
        return groups
    }
    private var playerBarIDs: [String] { playerBarGroups.flatMap { $0 } }
    private var playerBarWidth: CGFloat {
        guard compactBar else { return namedBarWidth }
        let keys = CGFloat(playerBarIDs.count)
        return keys * 46 + (keys - 1) * 2
    }
    private var namedBarWidth: CGFloat {
        let groups = playerBarGroups
        let keys = CGFloat(groups.reduce(0) { $0 + $1.count })
        let separators = CGFloat(max(0, groups.count - 1))
        return keys * PlayerActionLabel.width + (keys - 1 - separators) * Desk.pt(2) + separators * Desk.pt(21)
    }
    private var playerTrackRows: [[String]] {
        PlayerTracks.rows(audio: playback.audioTracks, subtitles: playback.subtitleTracks, canBeOff: playback.subtitlesCanBeOff)
    }

    /// Back and what is on screen: nothing else stands on the picture. No
    /// clock ("pourquoi mettre l'heure ? on s'en branle en fait de l'heure",
    /// David, 2/12), and its last key stands in the corner of the screen: the
    /// plan of the screen never shows over the player, which is one part.
    private var playerHeading: some View {
        HStack(alignment: .center, spacing: Desk.pt(14)) {
            playerPill("player-back", symbol: "chevron.backward", title: narrowPlayer ? nil : "Retour")
            playerTitle
            Spacer(minLength: Desk.pt(8))
            #if os(macOS) || os(tvOS)
            if playback.playingItem?.kind == .live {
                playerPill("player-programmes", symbol: "rectangle.stack", title: narrowPlayer ? nil : "Programmes")
            }
            #endif
            #if !os(tvOS)
            playerPill("player-full", symbol: playerButtonLabel("player-full").icon, title: nil)
            #endif
        }
        #if os(tvOS)
        .focusSection()
        #else
        .onHover { playerControlHover("heading", inside: $0) }
        #endif
    }

    private var playerTitle: some View {
        let item = playback.playingItem
        return HStack(spacing: Desk.pt(12)) {
            if let item, item.kind == .live, !narrowPlayer {
                ArtworkView(url: item.logoURL, fit: true) { Image(systemName: "tv").font(Desk.font(.title3)).foregroundStyle(.white.opacity(0.7)) }
                    .frame(width: Desk.pt(52), height: Desk.pt(38))
                    .padding(Desk.pt(5))
                    .background(.black.opacity(0.38), in: RoundedRectangle(cornerRadius: Desk.pt(11), style: .continuous))
            }
            VStack(alignment: .leading, spacing: Desk.pt(2)) {
                (item.map { Text(verbatim: $0.name) } ?? Text("Lecteur")).font(Desk.font(narrowPlayer ? .headline : .title2, .bold)).lineLimit(1)
                if !narrowPlayer { playerSubtitle }
            }
        }
        .foregroundStyle(.white)
        .shadow(color: .black.opacity(0.65), radius: 6, y: 2)
        .accessibilityElement(children: .combine)
    }

    /// Under the title: the direct and its number, or where a film or an
    /// episode stands in its catalogue.
    @ViewBuilder private var playerSubtitle: some View {
        if let item = playback.playingItem {
            if item.kind == .live {
                HStack(spacing: Desk.pt(7)) {
                    Circle().fill(.red).frame(width: Desk.pt(8), height: Desk.pt(8))
                    Text("EN DIRECT").font(Desk.font(.caption, .bold)).tracking(0.8)
                    Text(([visibleSlice.index(of: item.id).map { InterfaceLanguage.format("N° %lld", $0 + 1) }, item.group.isEmpty ? nil : item.group] as [String?])
                        .compactMap { $0 }.joined(separator: "  ·  "))
                        .font(Desk.font(.caption)).foregroundStyle(.white.opacity(0.78)).lineLimit(1)
                }
            } else {
                // The category of a film often repeats its genre.
                let genre = item.details.genre?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                let parts: [String?] = series != nil
                    ? [series?.name, item.seasonNumber.map { InterfaceLanguage.format("Saison %lld", $0) }, item.episodeNumber.map { InterfaceLanguage.format("Épisode %lld", $0) }]
                    : [item.details.year, item.details.duration, genre.isEmpty ? item.group : genre]
                let line = parts.compactMap { value -> String? in
                    guard let text = value?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty, text != "0" else { return nil }
                    return text
                }.prefix(3).joined(separator: "  ·  ")
                if !line.isEmpty { Text(line).font(Desk.font(.caption)).foregroundStyle(.white.opacity(0.78)).lineLimit(1) }
            }
        }
    }

    private func playerPill(_ id: String, symbol: String, title: String?) -> some View {
        let selected = playerButtonFocused(id) || hoveredPlayerButton == id
        let label = playerButtonLabel(id)
        return Button {
            pointerSelect(id); activateFocus()
            if page == .player { revealPlayerControls() }
        } label: {
            FluxFocused(id: id, logical: selected) { lit in
                HStack(spacing: Desk.pt(7)) {
                    Image(systemName: symbol).font(Desk.font(.callout, .bold))
                    if let title { Text(LocalizedStringKey(title)).font(Desk.font(.callout, .semibold)).lineLimit(1) }
                }
                .foregroundStyle(.white)
                .padding(.horizontal, Desk.pt(title == nil ? 12 : 15)).frame(minWidth: Desk.pt(40), minHeight: Desk.pt(40))
                .playerGlassKey(Capsule(), highlighted: lit, restingOpacity: 0)
                .fluxThemedMedia(radius: Desk.pt(20))
                .scaleEffect(lit && !reduceMotion ? 1.06 : 1)
                .animation(stillMotion ? nil : .easeOut(duration: 0.14), value: lit)
            }
        }
        .buttonStyle(FluxBareButtonStyle())
        .fluxFocus(nativeFocus, id: id).id(id)
        .accessibilityLabel(label.title).fluxHelp(label.title)
        .accessibilityAddTraits(playerButtonTraits(id))
        .accessibilityIdentifier("player-\(id)")
        .buttonRepeatBehavior(id == "rewind" || id == "forward" ? .enabled : .disabled)
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "player-\(id)").allowsHitTesting(false))
        #endif
        #if !os(tvOS)
        .onHover { inside in hoveredPlayerButton = inside ? id : (hoveredPlayerButton == id ? nil : hoveredPlayerButton) }
        #endif
    }

    /// The bar under the picture: a dock of what can be done while watching.
    private var playerBar: some View {
        let groups = playerBarGroups, compact = compactBar
        return VStack(spacing: Desk.pt(10)) {
            if playback.seekable && !playback.opening && playback.playbackError == nil {
                playerTimeline.frame(width: max(playerBarWidth, min(Desk.pt(560), playerWidth - 80)))
            }
            HStack(spacing: compact ? 2 : Desk.pt(2)) {
                ForEach(Array(groups.enumerated()), id: \.offset) { index, group in
                    if index > 0 && !compact {
                        Rectangle().fill(.white.opacity(0.16)).frame(width: 1, height: Desk.pt(40))
                            .padding(.horizontal, Desk.pt(10)).padding(.bottom, Desk.pt(18))
                    }
                    ForEach(group, id: \.self) { id in playerButton(id) }
                }
            }
        }
        .padding(.horizontal, compact ? 8 : Desk.pt(16)).padding(.top, Desk.pt(12)).padding(.bottom, Desk.pt(9))
        .fluxThemedMedia(radius: Desk.pt(30))
        #if os(tvOS)
        .frame(maxWidth: .infinity)
        .focusSection()
        #else
        .onHover { playerControlHover("dock", inside: $0) }
        #endif
    }

    private var playerTimeline: some View {
        PlayerTimeline(playback: playback, progress: playback.progress, scrubbing: $scrubbing,
                       seek: { playback.seek($0) }, liveRange: { playback.liveSeekRange },
                       seekLive: { playback.seekLive(to: $0) }, reveal: { revealPlayerControls() })
    }

    private var playerTracksPanel: some View {
        PlayerTracksPanel(audio: playback.audioTracks, subtitles: playback.subtitleTracks,
                          subtitlesCanBeOff: playback.subtitlesCanBeOff, stacked: narrowPlayer,
                          focusedID: focusShown || playerPanelFocusNative ? playerFocusedID : nil,
                          systemFocus: nativeFocus, accent: themeAccent,
                          selectAudio: { playback.selectAudioTrack($0) },
                          selectSubtitle: { playback.selectSubtitleTrack($0) },
                          close: { closePlayerTracks() })
        #if os(tvOS)
        .frame(maxWidth: .infinity)
        #else
        .onHover { playerControlHover("tracks", inside: $0) }
        #endif
    }
    /// The remote shows its own focus; a keyboard shows the selection it moves.
    private var playerPanelFocusNative: Bool {
        #if os(tvOS)
        true
        #else
        false
        #endif
    }
    /// Row of a panel of the player that the keyboard has selected; the
    /// panel reads the focus of a television by itself.
    private var playerFocusedID: String? {
        #if os(tvOS)
        nil
        #else
        remoteNavigationActive ? focusID : nil
        #endif
    }

    private func openPlayerTracks() {
        guard page == .player else { return }
        playerControlsTimer.cancel()
        if !cinemaControls { cinemaControls = true }
        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.18)) { playerTracks = true }
        focusPlayerTracks()
    }
    private func focusPlayerTracks(preferred: String? = nil) {
        let target = preferred.flatMap { id in playerTrackRows.contains { $0.contains(id) } ? id : nil }
            ?? PlayerTracks.entry(audio: playback.audioTracks, subtitles: playback.subtitleTracks,
                                  canBeOff: playback.subtitlesCanBeOff)
        focusID = target
        #if os(tvOS)
        // These buttons report their frames, not their IDs, to the screen.
        holdRemote(on: target) {
            playerTracks && playerChromeShown && !modalOpen && focusID == target
                && playerTrackRows.contains { $0.contains(target) }
        }
        #else
        Task { @MainActor in
            await Task.yield()
            guard page == .player, playerTracks, focusID == target else { return }
            systemFocus = target
        }
        #endif
    }
    private func closePlayerTracks() {
        guard playerTracks else { return }
        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.18)) { playerTracks = false }
        revealPlayerControls(on: PlayerTracks.buttonID)
    }
    /// The settings leave the picture: the remote returns to the key that
    /// opened them, and the commands hide again after their delay.
    private func closePlayerSettings() {
        guard playerSettings != nil else { return }
        playerSettings = nil
        revealPlayerControls(on: "engine")
    }

    private func playerButton(_ id: String) -> some View {
        let label = playerButtonLabel(id)
        let hold: (() -> Void)? = id == "favorite-toggle" ? { if let item = playerFavorite { quickFavorite(item) } } : nil
        return FluxHoldButton(hold: hold, action: {
            pointerSelect(id)
            activateFocus()
            if page == .player { revealPlayerControls() }
        }) {
            FluxFocused(id: id, logical: playerButtonFocused(id) || hoveredPlayerButton == id) { lit in
                PlayerActionLabel(symbol: label.icon, title: label.short, prominent: id == "playpause",
                                  highlighted: lit,
                                  active: playerButtonActive(id), tint: id == "favorite-toggle" ? .yellow : themeAccent,
                                  compact: compactBar)
            }
        }
        .buttonStyle(FluxBareButtonStyle())
        .fluxFocus(nativeFocus, id: id).id(id)
        .accessibilityLabel(label.title).fluxHelp(label.title)
        .accessibilityAddTraits(playerButtonTraits(id))
        .accessibilityIdentifier("player-\(id)")
        .buttonRepeatBehavior(id == "rewind" || id == "forward" ? .enabled : .disabled)
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "player-\(id)").allowsHitTesting(false))
        #endif
        #if os(tvOS)
        .onMoveCommand { direction in
            if FluxRemoteKeys.shared.receiveMove(direction) { return }
            let keys = playerBarIDs.filter { playback.seekable || ($0 != "rewind" && $0 != "forward") }
            guard let index = keys.firstIndex(of: id) else { return }
            let target: String
            switch direction {
            case .left: target = keys[max(0, index - 1)]
            case .right: target = keys[min(keys.count - 1, index + 1)]
            case .up: target = "player-back"
            default: target = id
            }
            revealPlayerControls(on: target)
        }
        #endif
        .disabled((id == "rewind" || id == "forward") && !playback.seekable)
        #if !os(tvOS)
        .onHover { inside in hoveredPlayerButton = inside ? id : (hoveredPlayerButton == id ? nil : hoveredPlayerButton) }
        #endif
    }
    /// `title` is spoken and shown as a tip; `short` is written under the key.
    private func playerButtonLabel(_ id: String) -> (title: String, icon: String, short: String) {
        let live = playback.playingItem?.kind == .live
        let skip = playback.settings.skipSeconds
        let label: (title: String, icon: String, short: String)
        switch id {
        case "player-programmes": label = ("Programmes de la chaîne", "rectangle.stack", "Programmes")
        case "player-back": label = ("Retour", "chevron.backward", "Retour")
        case "player-full": label = cinema ? ("Quitter le plein écran", "arrow.down.right.and.arrow.up.left", "Fenêtre") : ("Plein écran", "arrow.up.left.and.arrow.down.right", "Plein écran")
        case "previous": label = live ? ("Chaîne précédente", "backward.end.fill", "Précédente") : ("Épisode précédent", "backward.end.fill", "Précédent")
        case "next": label = live ? ("Chaîne suivante", "forward.end.fill", "Suivante") : ("Épisode suivant", "forward.end.fill", "Suivant")
        case "rewind": return (InterfaceLanguage.format("Reculer de %lld secondes", skip), "gobackward", "−" + InterfaceLanguage.format("%lld s", skip))
        case "forward": return (InterfaceLanguage.format("Avancer de %lld secondes", skip), "goforward", "+" + InterfaceLanguage.format("%lld s", skip))
        case "live-edge": label = ("Revenir au direct", "dot.radiowaves.left.and.right", "Direct")
        case "playpause": label = playback.pauses ? ("Pause", "pause.fill", "Pause") : ("Lecture", "play.fill", "Lecture")
        case "mute": label = playback.muted ? ("Rétablir le son", "speaker.slash.fill", "Son") : ("Couper le son", "speaker.wave.2.fill", "Son")
        case "zap-list": label = zapEpisodes ? ("Liste des épisodes", "list.bullet", "Épisodes") : ("Liste des chaînes", "list.bullet", "Chaînes")
        case "guide-tv": label = ("Guide TV", "calendar.day.timeline.left", "Guide TV")
        case "favorite-toggle":
            let favorite = playerFavorite.map { library.isFavorite($0) } ?? false
            label = ("Favoris et listes", favorite ? "star.fill" : "star", "Favori")
        case PlayerTracks.buttonID: label = ("Audio et sous-titres", "captions.bubble", "Langues")
        default: label = ("Réglages du lecteur", "gearshape", "Réglages")
        }
        return (InterfaceLanguage.text(label.title), label.icon, InterfaceLanguage.text(label.short))
    }
    /// What the star of the player keeps: the series of an episode, which the
    /// lists show. The episode itself, once kept, was found nowhere.
    private var playerFavorite: IPTVItem? {
        guard let item = playback.playingItem, item.kind == .series, !item.isSeriesCollection,
              let series, item.id.hasPrefix(series.id) else { return playback.playingItem }
        return series
    }
    private func playerButtonActive(_ id: String) -> Bool {
        switch id {
        case "favorite-toggle": return playerFavorite.map { library.isFavorite($0) } ?? false
        case "mute": return playback.muted
        case "zap-list": return zapListVisible
        default: return false
        }
    }
    /// The yellow of the star is for the eyes only. The sound says its state in
    /// its own name.
    private func playerButtonTraits(_ id: String) -> AccessibilityTraits {
        id != "mute" && playerButtonActive(id) ? .isSelected : []
    }
    /// A key of the player selected with the keyboard; on a television the
    /// key shows the focus of the system by itself.
    private func playerButtonFocused(_ id: String) -> Bool {
        #if os(tvOS)
        return false
        #else
        return remoteNavigationActive && focusID == id
        #endif
    }
    private func playerControlHover(_ region: String, inside: Bool) {
        if inside { hoveredPlayerControls.insert(region); revealPlayerControls() }
        else {
            hoveredPlayerControls.remove(region)
            // Removing an idle panel sends a final hover exit. It must not
            // immediately resurrect the very controls we have just hidden.
            if cinemaControls { revealPlayerControls() }
        }
    }
    /// A television is read from a sofa and its bar is walked key by key:
    /// the commands stay a little longer there.
    private var playerControlsDelay: UInt64 {
        #if os(tvOS)
        5_000_000_000
        #else
        3_000_000_000
        #endif
    }
    /// A delay within which the remote has to act, as long as on a device.
    /// Only a remote flow on a slow machine stretches it.
    private func patient(_ nanoseconds: UInt64) -> UInt64 {
        #if FLUX_CATALOG_UI_TESTING
        UInt64(Double(nanoseconds) * FluxFixturePatience.factor)
        #else
        nanoseconds
        #endif
    }
    /// The commands stay while a capture or a remote flow needs them.
    private var playerControlsHeld: Bool {
        #if FLUX_CATALOG_UI_TESTING
        fixtureHoldsControls
        #else
        false
        #endif
    }
    /// `on`: the key that receives the remote; `focus` alone means play/pause.
    private func revealPlayerControls(focus: Bool = false, on target: String? = nil) {
        guard page == .player, !programmePanel else { return }
        // While the channels are walked nothing brings the commands back by
        // itself; a request made for a key of theirs ends the walk.
        if zapSurfing {
            guard focus || target != nil else { return }
            zapSurfing = false
        }
        if !cinemaControls {
            withAnimation(reduceMotion ? nil : .easeOut(duration: 0.18)) { cinemaControls = true }
        }
        if focus || target != nil {
            let id = target ?? "playpause"
            focusID = id
            #if os(tvOS)
            holdRemote(on: id) { page == .player && playerControlsVisible && !modalOpen && !playerCovered }
            #else
            Task { @MainActor in
                await Task.yield()
                guard page == .player, playerControlsVisible, !modalOpen, !playerCovered else { return }
                systemFocus = id
            }
            #endif
        }
        guard playback.isPlaying, !playback.opening, playback.playbackError == nil, !playerCovered, !playerControlsHeld,
              hoveredPlayerControls.isEmpty, !scrubbing, !modalOpen, !voiceOverEnabled else {
            playerControlsTimer.cancel()
            return
        }
        playerControlsTimer.arm(after: patient(playerControlsDelay)) {
            guard page == .player, playback.isPlaying,
                  !playback.opening, playback.playbackError == nil, !playerCovered,
                  hoveredPlayerControls.isEmpty, !scrubbing, !modalOpen, !voiceOverEnabled else { return }
            hidePlayerControls()
        }
    }
    private func hidePlayerControls() {
        guard zapSurfing || (playback.isPlaying && !playback.opening && playback.playbackError == nil),
              !playerCovered, !playerControlsHeld, !scrubbing, !modalOpen, !voiceOverEnabled else { return }
        playerControlsTimer.cancel()
        hoveredPlayerControls.removeAll()
        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.22)) { cinemaControls = false }
        focusID = "cinema-controls"
        focusPicture()
    }
    /// The bare picture takes the remote: the control that waits there comes
    /// back with this update, and can take the focus only after it.
    private func focusPicture() {
        #if os(tvOS)
        holdRemote(on: "cinema-controls") { page == .player && !playerControlsVisible && !playerCovered }
        #else
        Task { @MainActor in
            await Task.yield()
            guard page == .player, !playerControlsVisible, !playerCovered else { return }
            systemFocus = "cinema-controls"
        }
        #endif
    }
    #if os(tvOS)
    private func focusSearchField() {
        cancelBrowsingRestore()
        pendingCatalogFocus = nil
        liveGroupSearchFocus = false
        let query = library.search
        focusID = DeskZone.searchID
        holdRemote(on: DeskZone.searchID) {
            page == .catalogue && heldItem == nil && !modalOpen && !deskCovered
                && focusID == DeskZone.searchID && library.search == query && pendingCatalogFocus == nil
        }
    }

    private func remoteHasReached(_ id: String) -> Bool {
        FluxFocusLedger.shared.real == id || (playerTracks && FluxPointerState.shared.controller?.hasFocus(on: id) == true)
    }

    private func releaseRemoteHold(_ id: String) {
        remoteHoldToken = UUID()
        remoteHold = nil
        if heldItem == nil, deskReturnTarget == id { deskReturnTarget = nil }
    }

    /// Hands the remote to a control of the player, and asks again until
    /// that control says it has it. The system declines a request made
    /// before the control can take it, the sooner as the Apple TV is
    /// slow, and the binding then reads as if the request had been
    /// granted: the remote was nowhere, on a screen that showed nothing
    /// selected. Track buttons report their frames, other controls their IDs.
    private func holdRemote(on id: String, inCatalogue: Bool = false, inColumn: Bool = false, while valid: @escaping () -> Bool) {
        let token = UUID()
        let screen = page
        if heldItem == nil, !pendingBrowseRestore, let prior = deskReturnTarget, prior != id {
            deskReturnTarget = nil
        }
        remoteHoldToken = token
        remoteHold = id
        remoteHoldReached = false
        Task { @MainActor in
            for attempt in 0..<15 {
                await Task.yield()
                guard remoteHoldToken == token, remoteHold == id, page == screen, valid() else { break }
                if remoteHasReached(id) { break }
                // A lazy list has to build the cell before it can answer.
                if inColumn { centreColumn(on: id) }
                if inCatalogue {
                    scrollToRestoredItem(id)
                    if attempt > 0 { FluxFocusLedger.recover() }
                }
                if id == DeskZone.searchID {
                    if attempt > 0 { searchFocus = false }
                } else { systemFocus = nil }
                await Task.yield()
                guard remoteHoldToken == token, remoteHold == id, page == screen, valid() else { break }
                if remoteHasReached(id) { break }
                if id == DeskZone.searchID { searchFocus = true } else { systemFocus = id }
                // The system rests on a row of the column and declines the
                // request: bring it back to the card the remote rested on,
                // and ask again from there.
                if inCatalogue, attempt >= 3, (attempt - 3) % 4 == 0, FluxFocusLedger.shared.real != id,
                   let origin = escapeOrigin, origin != id,
                   mountedBrowseFocusTargets.contains(origin) {
                    systemFocus = origin
                }
                try? await Task.sleep(nanoseconds: 100_000_000)
            }
            if remoteHoldToken == token, remoteHold == id {
                remoteHold = nil
                if heldItem == nil, deskReturnTarget == id { deskReturnTarget = nil }
                // Opened while its frame was shorter, the list may stand past its end.
                if inCatalogue { settleCatalogueStrips() }
            }
        }
    }
    #endif

    private var groupsPanel: some View {
        panel("\(InterfaceLanguage.text(library.scopeGrouping == .provider ? "Catégories" : library.scopeGrouping.title)) · \(InterfaceLanguage.text(library.contentKind.frenchTitle))") {
            TextField("Filtrer les catégories", text: $library.groupSearch).fluxFieldStyle()
            Button("Toutes les catégories") { group = nil; showingGroups = false }
            LazyVStack(alignment: .leading, spacing: 8) {
                ForEach(groups.filter { groupSearch.isEmpty || library.groupTitle($0).localizedStandardContains(groupSearch) }, id: \.self) { name in
                    Button { library.selectedPresetID = nil; group = name; showingGroups = false } label: { HStack { Text(library.groupTitle(name)).lineLimit(2); Spacer(); if group == name { Image(systemName: "checkmark") } }.padding(10).frame(maxWidth: .infinity, alignment: .leading).background(.white.opacity(0.07), in: RoundedRectangle(cornerRadius: 12)) }.buttonStyle(.plain)
                }
            }
            Button("Fermer") { showingGroups = false }
        }
    }
    private var sourcesPanel: some View {
        panel("Sources") {
            ForEach(library.sources) { source in
                HStack {
                    Button { showingSources = false; Task { await library.selectSource(source.id) } } label: { Label(source.name, systemImage: source.symbol).frame(maxWidth: .infinity, alignment: .leading) }.buttonStyle(.bordered)
                    if source.kind != .m3uFile { Button("Modifier") { showingSources = false; DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { editingSource = source } } }
                    Button(role: .destructive) { library.removeSource(source) } label: { Image(systemName: "trash") }
                }
            }
            Button("Ajouter une source") { showingSources = false; DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { addingSource = true } }.buttonStyle(.borderedProminent)
            Button("Fermer") { showingSources = false }
        }
    }
    private var listsPanel: some View {
        panel("\(InterfaceLanguage.text("Listes")) · \(InterfaceLanguage.text(library.contentKind.frenchTitle))") {
            Button("Catalogue complet") { showAllCatalog(); showingLists = false }
            ForEach(library.currentPresets) { preset in
                HStack {
                    Button {
                        if library.contentKind == .live { selectLivePreset(preset.id) }
                        else { continueOnly=false; group=nil; library.selectedPresetID = preset.id }
                        showingLists = false
                    } label: { Label(presetName(preset) + " (\(preset.itemIDs.count))", systemImage: AutoShelf(listID: preset.id)?.symbol ?? "star").frame(maxWidth: .infinity, alignment: .leading) }.buttonStyle(.bordered)
                    if !preset.isDefault && !preset.isAutomatic {
                        Button("Renommer") { afterListsDismiss = { presetEditor = PresetEditor(kind: preset.kind, existing: preset) }; showingLists = false }
                        Button(role: .destructive) { afterListsDismiss = { deletingPreset = preset }; showingLists = false } label: { Image(systemName: "trash") }
                    }
                }
            }
            Button("Nouvelle liste") { afterListsDismiss = { presetEditor = PresetEditor(kind: library.contentKind, existing: nil) }; showingLists = false }.buttonStyle(.borderedProminent)
            Button("Fermer") { showingLists = false }
        }
    }
    private func itemPanel(_ item: IPTVItem) -> some View {
        FavoriteAssignmentSheet(item: item, close: { itemOptions = nil },
                                dockChoices: dockChoices(for: item), dockPreferred: itemDockExtra?.id,
                                actions: titleActions(for: item), act: { perform($0, on: item) })
            .environmentObject(library)
    }

    // MARK: What can be done with a title

    /// The title stands in the catalogue on screen, and not in the dock, on
    /// the home screen or behind its own fiche.
    private func heldInCatalogue(_ item: IPTVItem) -> Bool {
        guard page == .catalogue, heldItem == nil, library.contentKind == item.kind else { return false }
        #if os(macOS) || os(tvOS)
        if let id = focusID, DockEntry.isShelfID(id) { return false }
        #endif
        return true
    }

    /// What the place where a title is held allows: its own fiche already
    /// plays it, and a child hides nothing.
    private func titleActions(for item: IPTVItem) -> [TitleAction] {
        guard page != .player else { return [] }
        let opened = heldItem?.id == item.id || (page == .series && series?.id == item.id)
        let grown = !library.personalProfile.isChild, inCatalogue = heldInCatalogue(item)
        let entry = playback.history.entries[library.historyID(for: item)]
        var result: [TitleAction] = []
        if item.kind == .live {
            result.append(TitleAction(kind: .play, title: "Regarder", symbol: "play.fill"))
            result.append(TitleAction(kind: .guide, title: "Guide TV", symbol: "calendar"))
        } else if !opened {
            let begun = item.isSeriesCollection ? library.hasEpisodeWatched(of: item) : entry?.resumable == true
            result.append(TitleAction(kind: .play, title: begun ? "Reprendre" : "Lire", symbol: "play.fill"))
            result.append(TitleAction(kind: .open, title: item.isSeriesCollection ? "Voir les saisons" : "Voir la fiche",
                                      symbol: item.isSeriesCollection ? "square.stack" : "info.circle"))
        }
        if item.kind == .movie {
            let seen = entry?.completed == true
            result.append(TitleAction(kind: .watched, title: seen ? "Marquer comme non vu" : "Marquer comme vu", symbol: seen ? "eye.slash" : "eye"))
        }
        if grown, item.isSeriesCollection {
            let followed = library.follows(item)
            result.append(TitleAction(kind: .follow, title: followed ? "Ne plus suivre" : "Suivre", symbol: followed ? "bell.slash" : "bell"))
        }
        if grown, inCatalogue { result.append(TitleAction(kind: .hide, title: "Masquer", symbol: "minus.circle")) }
        if inCatalogue, item.kind != .live { result.append(TitleAction(kind: .look, title: "Affichage", symbol: "square.grid.2x2")) }
        if grown, !opened { result.append(TitleAction(kind: .more, title: "Autres options", symbol: "ellipsis")) }
        return result
    }

    private func perform(_ action: TitleAction.Kind, on item: IPTVItem) {
        switch action {
        case .play:
            let inCatalogue = heldInCatalogue(item)
            #if os(macOS) || os(tvOS)
            let extra = heldShortcut(of: item), tile = itemHomeTile
            #endif
            replaceItemPanel {
                #if os(macOS) || os(tvOS)
                // From the home screen and the dock, as their own keys do.
                if let tile { openHomeTitle(item, standingFor: tile.resume, resuming: true, from: HomeTileFocus(shownPlace, tile.id)); return }
                guard inCatalogue else { openShortcut(extra ?? DockShortcut(item: item), resuming: true, title: extra == nil ? item : nil); return }
                #endif
                setPreview(item)
                library.selectedItemID = item.id
                if item.isSeriesCollection { loadSeries(item, play: true) } else { series = nil; seasons = []; playItem(item) }
            }
        case .open:
            let inCatalogue = heldInCatalogue(item)
            #if os(macOS) || os(tvOS)
            let extra = heldShortcut(of: item), tile = itemHomeTile
            #endif
            replaceItemPanel {
                #if os(macOS) || os(tvOS)
                if let tile { openHomeTitle(item, standingFor: tile.resume, resuming: false, from: HomeTileFocus(shownPlace, tile.id)); return }
                guard inCatalogue else { openShortcut(extra ?? DockShortcut(item: item), resuming: false, title: extra == nil ? item : nil); return }
                #endif
                openItem(item)
            }
        case .watched:
            let id = library.historyID(for: item)
            playback.setWatched(id, playback.history.entries[id]?.completed != true)
        case .guide:
            let tile = itemHomeTile
            replaceItemPanel { presentProgrammeGuide(for: item, from: tile.map { HomeTileFocus(shownPlace, $0.id) }) }
        case .follow:
            do { try library.follow(item, !library.follows(item)) } catch { library.alertMessage = error.localizedDescription }
        case .hide:
            // The remote goes to the title beside it: this one is about to leave.
            let beside = visibleSlice.adjacent(to: item.id, offset: 1) ?? visibleSlice.adjacent(to: item.id, offset: -1)
            itemOptions = nil
            do {
                try library.editProfile { $0.hiddenIDs.insert(item.id) }
                library.browseItemID = beside?.id
                favoriteNotice(InterfaceLanguage.text("Titre masqué. Réglages › Bibliothèque › Ma bibliothèque le rend."))
            } catch { library.alertMessage = error.localizedDescription }
        case .look: replaceItemPanel { displayPanel = true }
        case .more:
            let mark = itemOptionsMark
            replaceItemPanel { personalMark = .some(mark); personalItem = item }
        }
    }
    #if os(macOS) || os(tvOS)
    /// The season or the episode whose icon of the dock is held, which stands for that series.
    private func heldShortcut(of item: IPTVItem) -> DockShortcut? {
        itemDockExtra.flatMap { $0.itemID == item.id || dockItem($0)?.id == item.id ? $0 : nil }
    }
    #endif
    /// A phone shows one sheet at a time: the next one waits for the panel of
    /// the title to be gone. On a desk both stand in the window.
    private func replaceItemPanel(with show: @escaping () -> Void) {
        itemOptions = nil
        show()
    }
    /// The way the catalogue runs, as the panel of its display shows it.
    private var shownAxis: Binding<CatalogScrollAxis> {
        Binding(get: { catalogScrollAxis }, set: { choice in
            guard choice != catalogScrollAxis else { return }
            catalogAxisChoice = choice
            recenterCatalogSelection()
        })
    }
    private var enginesPanel: some View {
        PlaybackSettingsView(playback: playback, startAtDiagnostic: diagnosticSettings, overPlayback: page == .player) { showingEngines = false }
            .opacity(loadingCovers ? 0 : 1)
            .overlay { if loadingCovers { ListLoadingScreen { library.cancelLoading() } } }
            #if !os(tvOS)
            .interactiveDismissDisabled(loadingCovers)
            #endif
            .environmentObject(library)
    }
    private func panel<V: View>(_ title: String, @ViewBuilder content: () -> V) -> some View {
        let sheet = ScrollView { VStack(alignment: .leading, spacing: 18) { Text(title).font(.title.bold()); content() }.padding(28).frame(maxWidth: .infinity, alignment: .leading) }.fluxSheetSize(width: 680, height: 500)
        return sheet.fluxWindow(radius: Desk.pt(26))
    }
    private func mediaIcon(_ kind: IPTVMediaKind) -> String { switch kind { case .live: "tv"; case .movie: "film"; case .series: "rectangle.stack" } }
    private func updateColumns(_ width: CGFloat) {
        let usable = width - (showRemote && width >= 800 ? 215 : 0)
        compactChrome = usable < 900
        #if os(macOS) || os(tvOS)
        updateDeskColumns(usable)
        #else
        updateLegacyColumns(usable)
        #endif
    }
    private func updateLegacyColumns(_ usable: CGFloat) {
        #if os(tvOS)
        liveSidebarVisible = false
        #else
        liveSidebarVisible = library.contentKind == .live && usable >= 920
        #endif
        if library.contentKind == .live {
            let channelWidth = usable - (televisionLayout ? 92 : 48) - (liveSidebarVisible ? liveSidebarWidth + 18 : 0)
            #if os(tvOS)
            let minimumTile: CGFloat = 360
            let gap: CGFloat = 24
            #else
            let minimumTile: CGFloat = 274
            let gap: CGFloat = 12
            #endif
            let estimated = (channelWidth + gap) / (minimumTile + gap)
            columns = estimated.isFinite ? Int(max(1, min(televisionLayout ? 4 : 6, estimated))) : 3
        } else {
            let gap = catalogLook.isSleeve && catalogSpacing == .tight ? 4 : CGFloat(catalogCells.columnGap)
            let estimated = (usable - 32 + gap) / (cardWidth + gap)
            columns = estimated.isFinite ? Int(max(catalogLook == .list ? 1 : 2, min(10, estimated))) : 5
        }
    }
    private func pointerSelect(_ id: String) {
        cancelBrowsingRestore()
        #if !os(tvOS)
        remoteNavigationActive = false
        #endif
        zoneMode = false
        focusID = id
    }
    /// `fromTheTop`: the section opens on its first title, not on the one
    /// it was left on.
    private func changeKind(_ kind: IPTVMediaKind, fromTheTop: Bool = false) {
        library.flushBrowsingPreferences()
        home()
        library.contentKind = kind
        opensFromTheTop = fromTheTop
        if fromTheTop { library.browseItemID = nil }
        restoreBrowsingContext()
    }
    /// Wait for the matching source and filters before restoring a channel or
    /// poster. A remembered selection never opens a player on app launch.
    private func restoreBrowsingContext() {
        // Nothing of a section is given back on the home screen: the section
        // gives it back when it opens.
        if usesDesk && page == .home {
            cancelBrowsingRestore()
            return
        }
        browseRestoreTask?.cancel()
        #if os(tvOS)
        pendingBrowseFocus = nil
        #endif
        pendingBrowseRestore = true
        pendingCatalogFocus = nil
        showingSearch = !library.search.isEmpty
        // A failed load has no focus destination to wait for. Release the
        // pending state so reconnect/error controls keep normal navigation.
        // A later source selection or successful install starts restoration
        // again through selectedSourceID/browsingRevision observations.
        if library.sources.isEmpty || library.credentialIssue != nil ||
           (!library.browsingCatalogReady && !library.isLoading) {
            cancelBrowsingRestore()
            return
        }
        guard library.browsingCatalogReady, !library.isLoading, !library.isFiltering, !library.sources.isEmpty,
              library.credentialIssue == nil else { return }
        let revision = library.browsingRevision
        let source = library.selectedSourceID
        let kind = library.contentKind
        let context = catalogFocusContext
        // The list read after the section opened gives back the title it had
        // kept: on the Apple TV of David, the films, opened while the list
        // was loading, stood again in the middle of the second row (2/12).
        if opensFromTheTop, kind != .live { library.browseItemID = nil }
        opensFromTheTop = false
        let rememberedItemID = library.browseItemID
        browseRestoreTask = Task { @MainActor in
            await Task.yield()
            guard !Task.isCancelled, library.browsingRevision == revision,
                  library.selectedSourceID == source, library.contentKind == kind,
                  catalogFocusContext == context,
                  !library.isLoading, !library.isFiltering, page == .catalogue,
                  heldItem == nil, !modalOpen else { return }
            rebuildResumeSlice()
            library.catalogPage = 0
            let target: String
            if let item = visibleSlice.item(id: rememberedItemID) {
                revealCatalogItem(item.id)
                setPreview(item)
                target = item.id
            } else {
                // The search, shown in another kind, keeps the remote on the
                // row of its column that chose it when it finds nothing there.
                let empty = emptyCatalogFocus
                #if os(tvOS)
                // Nothing is remembered here: the remote starts on the first
                // title, in the content, rather than on a control beside it.
                if let first = visible.first {
                    revealCatalogItem(first.id)
                    setPreview(first)
                    target = first.id
                } else { target = empty }
                #else
                target = empty
                #endif
            }
            #if os(tvOS)
            // A reload may have dropped the title we came back from.
            if let prior = deskReturnTarget, prior != target {
                deskReturnTarget = visibleSlice.item(id: target) == nil ? nil : target
            }
            if target.hasPrefix("tab-") || target.hasPrefix("search-kind-") || target == DeskZone.backID {
                // An empty section: its key of the dock, or Back without
                // the dock, is always on screen.
                pendingBrowseFocus = nil
                pendingBrowseRestore = false
                browseRestoreTask = nil
                handDeskFocus(to: target)
                return
            }
            pendingBrowseFocus = BrowseRestoreFocusRequest(revision: revision, context: context, targetID: target)
            focusID = target
            // A return to the same remembered item does not change the
            // selection: its cell, which a lazy list has yet to build, is
            // brought on screen all the same.
            scrollToRestoredItem(target)
            resolveBrowseRestoreFocus()
            // The first scroll can precede the lazy grid itself. If neither
            // focus nor appearance fires, let the bounded retries mount it.
            if pendingBrowseFocus != nil {
                try? await Task.sleep(for: .milliseconds(200))
                guard !Task.isCancelled else { return }
                resolveBrowseRestoreFocus(retryScroll: true)
            }
            #else
            focusID = target
            searchFocus = false
            liveGroupSearchFocus = false
            systemFocus = target
            pendingBrowseRestore = false
            Task { @MainActor in
                await Task.yield()
                guard page == .catalogue, focusID == target else { return }
                scrollCatalog(to: target, reader: scrolls.pane, opening: true)
            }
            #endif
            if !Task.isCancelled { browseRestoreTask = nil }
        }
    }
    #if os(tvOS)
    private func scrollToRestoredItem(_ id: String) {
        // The catalogue waited in its place: a title that stands whole there stays where it was left.
        if page == .catalogue, mountedBrowseFocusTargets.contains(id), let index = visibleSlice.index(of: id),
           scrolls.strips.shows(index / catalogStripSpan) { return }
        scrollCatalog(to: id, reader: scrolls.pane, opening: true)
    }

    private func browseFocusTargetAppeared(_ id: String) {
        mountedBrowseFocusTargets.appeared(id)
        resolveBrowseRestoreFocus()
    }
    /// Gives the remote to a title of the catalogue when the catalogue comes
    /// back on screen, after a stream or the shelf of a series. Its cell
    /// returns with that update and cannot take the focus yet: tvOS 26 then
    /// settles on a control beside the list. The catalogue already waits for
    /// the cell of the title it remembers: this title becomes that one, be
    /// it a channel reached by zapping, which the catalogue never selected.
    private func focusWhenBackOnScreen(_ id: String) {
        deskReturnTarget = id
        library.browseItemID = id
        // The cell that was on screen before left with its page, unless the
        // catalogue waited there: it has been told of nothing, and is there.
        if !screens.holdsCatalogue { mountedBrowseFocusTargets.forget(id) }
        browserHasEnteredFocus = true
        focusID = id
        restoreBrowsingContext()
    }
    private func resolveBrowseRestoreFocus(retryScroll: Bool = false) {
        guard pendingBrowseRestore, let request = pendingBrowseFocus else { return }
        guard request.revision == library.browsingRevision, request.context == catalogFocusContext else {
            cancelBrowsingRestore()
            return
        }
        guard !library.isLoading, !library.isFiltering, page == .catalogue,
              heldItem == nil, !modalOpen,
              retryScroll || (browserHasEnteredFocus && mountedBrowseFocusTargets.contains(request.targetID)) else { return }
        // Consume before writing: subsequent remote navigation, including a
        // deliberate move back into Search, must never be pulled to this item.
        pendingBrowseFocus = nil
        pendingBrowseRestore = false
        searchFocus = false
        liveGroupSearchFocus = false
        focusID = request.targetID
        sendRemote(to: request.targetID) { page == .catalogue && heldItem == nil && !modalOpen }
    }
    #endif
    private func cancelBrowsingRestore() {
        browseRestoreTask?.cancel()
        browseRestoreTask = nil
        #if os(tvOS)
        // A cancelled stream/series restoration may never reach holdRemote.
        // Release its default-focus preference without clearing an unrelated
        // fiche handoff, which has no pending browsing restoration.
        if pendingBrowseRestore || pendingBrowseFocus != nil { deskReturnTarget = nil }
        #endif
        pendingBrowseRestore = false
        #if os(tvOS)
        pendingBrowseFocus = nil
        #endif
    }
    private func focusFirstItem() {
        guard page == .catalogue, heldItem == nil, !modalOpen, !searchFocus, !liveGroupSearchFocus else { return }
        cancelBrowsingRestore()
        pendingCatalogFocus = catalogFocusContext
        #if !os(tvOS)
        catalogFocusTask?.cancel()
        catalogFocusTask = nil
        #endif
        resolveCatalogFocus()
    }
    /// Where the remote goes when a catalogue shows nothing: the icon of the
    /// section in the bar. A search that finds nothing leaves it in its
    /// column, on where it looked: another kind is one press away, and OK
    /// on the icon of the bar would have left the search. The handoff is
    /// acknowledged on this same control.
    private var emptyCatalogFocus: String {
        #if os(macOS) || os(tvOS)
        // The screen of the search is the desk's: iPhone and iPad have none.
        if library.searchScreen { return Self.searchKindID(library.contentKind) }
        #endif
        // Without the bar, Back at the top of the column.
        return dockShown ? currentDockID : DeskZone.backID
    }
    private func resolveCatalogFocus() {
        guard let request = pendingCatalogFocus else { return }
        guard request == catalogFocusContext, page == .catalogue, heldItem == nil,
              !modalOpen, !searchFocus, !liveGroupSearchFocus else {
            pendingCatalogFocus = nil
            return
        }
        guard !library.isFiltering else { return }
        let target = visible.first?.id ?? emptyCatalogFocus
        // Publish the destination in the results transaction. In particular,
        // an empty list must move toward its existing header before the native
        // engine can fall back to the search field and cancel this handoff.
        focusID = target
        #if os(tvOS)
        // Both result cards and empty-search rows report actual focus.
        // A binding write alone can succeed before either is mounted.
        pendingCatalogFocus = nil
        holdRemote(on: target, inCatalogue: visible.first != nil) {
            page == .catalogue && heldItem == nil && !modalOpen && !library.isFiltering
                && request == catalogFocusContext && focusID == target
                && (visible.first?.id ?? emptyCatalogFocus) == target
        }
        #if FLUX_CATALOG_UI_TESTING
        reportSearchFocusFixture()
        #endif
        #else
        catalogFocusTask?.cancel()
        catalogFocusTask = Task { @MainActor in
            defer {
                if !Task.isCancelled {
                    catalogFocusTask = nil
                    if pendingCatalogFocus == request {
                        pendingCatalogFocus = nil
                        #if FLUX_CATALOG_UI_TESTING
                        reportSearchFocusFixture()
                        #endif
                    }
                }
            }
            await Task.yield()
            // AppKit can leave the focus on a header without another
            // callback. Never keep filtering subsequent moves indefinitely.
            for attempt in 0...6 {
                guard !Task.isCancelled, pendingCatalogFocus == request,
                      request == catalogFocusContext, page == .catalogue, heldItem == nil,
                      !library.isFiltering, !modalOpen, !searchFocus, !liveGroupSearchFocus,
                      focusID == target, (visible.first?.id ?? emptyCatalogFocus) == target,
                      systemFocus != target else { return }
                if attempt > 0, visibleSlice.item(id: systemFocus) != nil { return }
                systemFocus = target
                do { try await Task.sleep(for: .milliseconds(150)) } catch { return }
            }
        }
        #endif
    }
    #if FLUX_CATALOG_UI_TESTING
    private func reportSearchFocusFixture(keysPlayed: Bool = false) {
        #if os(macOS)
        // In the settings the keyboard is on a control of theirs, or in the dock.
        let focusID = page == .settings ? settingsKeys.focus ?? self.focusID : self.focusID
        #endif
        fixtureSearchObservation?(CatalogSearchFocusSnapshot(focusID: focusID, nativeFocusID: systemFocus, query: library.search,
            filtering: library.isFiltering, pending: pendingCatalogFocus != nil, heldItemID: heldItem?.id, keysPlayed: keysPlayed))
    }
    #endif
    private func search(recordingOrigin: Bool = true, submitting query: String? = nil) {
        guard !modalOpen else { return }
        #if os(macOS) || os(tvOS)
        homeReturn = nil
        #endif
        cancelBrowsingRestore()
        cancelEntrance()
        #if os(macOS) || os(tvOS)
        // Back leaves the search for the screen it was opened from, however
        // that screen was reached: one shown at launch was not recorded.
        if recordingOrigin, page == .catalogue, !library.searchScreen { recordPlace() }
        #endif
        if page != .catalogue { home() } else { dismissCaseImmediately() }
        liveGroupSearchFocus = false
        showingSearch = !usesDesk && (televisionLayout || library.contentKind != .live)
        searchFocus = query == nil
        #if os(macOS) || os(tvOS)
        // The search is a screen of its own, with its column and its
        // pictures; a list of favourites stays among the favourites.
        if favoritesMode { favoritesMode = false; library.selectedPresetID = nil; library.favoriteDockSectionID = nil }
        newListKind = nil; renamingList = false; confirmingListDeletion = false
        // The section comes back on the title it shows, even one that the
        // remote never moved to: the one the screen opened on.
        if !library.searchScreen, library.browseItemID == nil, let id = previewID, visibleSlice.item(id: id) != nil {
            library.browseItemID = id
        }
        library.enterSearchScreen()
        library.wantProgrammes(for: [])
        recordPlace()
        sidebarCountries = false
        if let query { searchAgain(query); return }
        #if os(tvOS)
        focusSearchField()
        #else
        // The field may only mount with this update, after leaving the settings.
        let token = caseToken
        Task { @MainActor in
            await Task.yield()
            guard caseToken == token, page == .catalogue, library.searchScreen,
                  heldItem == nil, !modalOpen, pendingCatalogFocus == nil else { return }
            searchFocus = true
        }
        #endif
        #endif
    }
    private func openItem(_ item: IPTVItem) {
        guard library.mayOpen(item) else { return }
        // While a query is filtering, visibleSlice can still contain the old
        // matches. A quick second OK must not open one of those stale items.
        guard page != .catalogue || !library.isFiltering else { return }
        cancelBrowsingRestore()
        #if os(macOS) || os(tvOS)
        // Back returns to the catalogue that it was opened from.
        cancelShortcut()
        homeReturn = nil
        #endif
        // A title opened from the search keeps its query among the last ones.
        library.rememberSearch()
        library.selectedItemID = item.id
        setPreview(item)
        if item.isSeriesCollection {loadSeries(item)}
        else if item.kind != .live {showCase(item)}
        else {series=nil;seasons=[];playItem(item)}
    }
    /// `wanted` and `episodeID`: a shortcut of the dock leads to a season
    /// or to an episode, which `play` starts at once.
    private func loadSeries(_ item: IPTVItem, season wanted: Int? = nil, episodeID: String? = nil, play: Bool = false) {
        #if os(macOS)
        hoveredCatalogItemID = nil
        #endif
        cancelEntrance();dismissCaseImmediately();livePreview.stop();searchFocus=false
        seriesTask?.cancel()
        let token = UUID(); seriesRequest = token; series = item; page = .series; seasons = []; lateSeasons = []; seasonNumber=nil; episodesFailed = false; episodesLoading = true
        focusSeriesControl("series-back", request: token)
        seriesTask=Task { @MainActor in
            do {
                // What was kept shows at once; the provider says later what came since.
                let renew: @MainActor ([IPTVSeason]) -> Void = { given in
                    guard seriesRequest == token, series?.id == item.id, !seasons.isEmpty else { return }
                    // The list of the episode that plays, or that is about to, is not changed
                    // under its viewer: an episode named otherwise closed it, and no other one
                    // came after it.
                    lateSeasons = given
                    takeLateSeasons()
                }
                // To play at once, the episode to go on with is the provider's to say.
                let result = try await library.seasons(for: item, renewed: play ? nil : renew)
                guard !Task.isCancelled,seriesRequest == token, page == .series else { return }
                let asked = result.first { $0.number == wanted && wanted != nil }
                    ?? episodeID.flatMap { id in result.first { $0.episodes.contains { $0.id == id } } }
                let candidates = (asked.map { [$0] } ?? result).lazy.map(\.episodes).joined()
                // As on its fiche: an episode left halfway long ago no longer
                // comes before the one that follows the last one seen.
                let nextID = episodeID ?? playback.history.episodeToResume(among: candidates.map(\.id))
                let shown = asked ?? result.first { season in season.episodes.contains { $0.id == nextID } } ?? result.first
                seasons = result; seasonNumber = shown?.number; episodesLoading = false
                if let shown {
                    // A season that its provider took away is not replaced by another one: what
                    // there is shows, to choose from.
                    let isGone = wanted != nil && asked == nil
                    let chosen = shown.episodes.first { $0.id == nextID } ?? (episodeID == nil ? shown.episodes.first : nil)
                    if play, !isGone, let chosen { playItem(chosen) }
                    // Nothing plays, or is about to, and nothing is asked: its episodes are there to choose from.
                    if page == .series, !asksResume, entranceItem == nil { showSeason(shown, episodeID: nextID) }
                } else if focusID == "series-back" {
                    focusSeriesControl("series-back", request: token)
                }
            } catch {
                guard !Task.isCancelled,seriesRequest == token,page == .series else{return}
                episodesLoading = false; episodesFailed = true
                focusSeriesControl("series-retry", request: token)
            }
            if seriesRequest == token {seriesTask=nil}
        }
    }
    private func focusSeriesControl(_ id: String, request: UUID) {
        focusID = id
        #if os(tvOS)
        holdRemote(on: id) {
            page == .series && seriesRequest == request && heldItem == nil && !modalOpen && focusID == id
        }
        #endif
    }
    /// The episodes that came while a question was asked, or while a video was about to begin.
    private func takeLateSeasons() {
        guard !lateSeasons.isEmpty, page == .series, !asksResume, entranceItem == nil else { return }
        seasons = lateSeasons; lateSeasons = []
        if !seasons.contains(where: { $0.number == seasonNumber }) { seasonNumber = seasons.first?.number }
    }
    /// To play at once, the fiche of a series was passed over: it opens when its episode is given up.
    private func showEpisodesPassedOver(_ episode: IPTVItem) {
        // An episode chosen beside another one that plays on leaves its seasons as they are.
        guard page == .series else { return }
        takeLateSeasons()
        // A fiche that stands shows those of today, its episode chosen again by its number.
        guard heldItem == nil else { return }
        let episode = episodeOfToday(episode)
        guard let season = episode.flatMap({ episode in seasons.first { $0.episodes.contains { $0.id == episode.id } } }) ?? seasons.first else { return }
        showSeason(season, episodeID: episode?.id)
    }
    /// A question of where to resume is asked, or its answer is still to run.
    private var asksResume: Bool { resumeChoice != nil || resumeClosing != nil }
    private func focusSeason(_ season:IPTVSeason) {
        seasonNumber=season.number;pointerSelect(SeriesSeasonShelf.focusID(season))
    }
    private func showSeason(_ season:IPTVSeason,episodeID:String? = nil, returning: Bool = false) {
        guard let collection=series,seasons.contains(where:{$0.number == season.number}) else{return}
        seasonNumber=season.number;focusID=SeriesSeasonShelf.focusID(season)
        showCase(collection,season:season.number,episodeID:episodeID, returning: returning)
    }
    private func playItem(_ requested: IPTVItem, following: Bool = false) {
        guard library.mayOpen(requested) else { return }
        if nextEpisodeCountdown != nil { cancelNextEpisode() }
        let item = library.preferredVersion(for: requested)
        library.rememberIdentity(of: item)
        guard !item.isSeriesCollection else { loadSeries(item); return }
        if item.kind != .live, playback.resumeEnabled, let seconds = playback.resumeSeconds(for: item) {
            resumeChoice = ResumeChoice(item: item, seconds: seconds, following: following)
        } else {
            beginPlayback(item, fromBeginning: false, following: following)
        }
    }

    private func answer(_ choice: ResumeChoice, fromBeginning: Bool) {
        #if os(macOS) || os(tvOS)
        if let tile = choice.home {
            openShortcut(DockShortcut(item: choice.item), resuming: true, fromBeginning: fromBeginning, from: tile)
            return
        }
        #endif
        guard let episode = episodeOfToday(choice.item), library.mayOpen(episode) else {
            // Gone while the question was asked: the fiche shows those of today.
            showEpisodesPassedOver(choice.item); return
        }
        // Numbered anew since the question: where it stood is under its former number.
        beginPlayback(episode, fromBeginning: fromBeginning, resumeAt: fromBeginning || episode.id == choice.item.id ? nil : choice.seconds,
                      following: choice.following)
    }

    private func beginPlayback(_ requested: IPTVItem, fromBeginning: Bool, resumeAt: Double? = nil, following: Bool = false) {
        guard library.mayOpen(requested) else { return }
        let item = library.preferredVersion(for: requested)
        library.rememberIdentity(of: item)
        cancelEntrance()
        do {
            #if FLUX_CATALOG_UI_TESTING
            let urls = playback.simulates(item) ? [] : try library.playbackURLs(for: item)
            #else
            let urls = try library.playbackURLs(for: item)
            #endif
            let entering = page != .player
            #if os(macOS)
            // The catalogue waits under the video: no pointer is on it.
            if entering { hoveredCatalogItemID = nil }
            #endif
            var preview: AVPlayer?
            var blind: Set<URL> = []
            if entering, item.kind == .live {
                #if os(macOS)
                livePlayerOpenedWithKeyboard = remoteNavigationActive
                #endif
                // The picture of the tile goes on in the player: what it has
                // opened is not opened again.
                blind = livePreview.blindURLs(for: item.id)
                preview = livePreview.takePlayingPlayer(for: item.id)
                #if os(macOS) || os(tvOS)
                // Opened from the home screen, whose section has just taken its place.
                if preview == nil { preview = homeMemory.takePicture(of: item.id) }
                #endif
            }
            livePreview.stop()
            #if os(macOS) || os(tvOS)
            // A cancelled resume or a missing URL never starts a sequence.
            followingEpisode = following
            startPlayback(item, urls: urls, entering: entering, fromBeginning: fromBeginning, resumeAt: resumeAt, preview: preview, blind: blind)
            #else
            dismissCaseImmediately()
            guard entering && !reduceMotion && preview == nil else {
                startPlayback(item, urls: urls, entering: entering, fromBeginning: fromBeginning, resumeAt: resumeAt, preview: preview, blind: blind)
                return
            }
            entranceItem = item; entranceExpanded = false
            entranceTask = Task { @MainActor in
                await Task.yield()
                guard !Task.isCancelled else { return }
                withAnimation(.easeInOut(duration: 0.42)) { entranceExpanded = true }
                try? await Task.sleep(nanoseconds: 460_000_000)
                guard !Task.isCancelled else { return }
                // The decorative view is removed before the decoder is started.
                entranceItem = nil; entranceExpanded = false
                entranceTask = nil
                // The episodes of today may have come meanwhile: the one that starts is that of today.
                guard let today = episodeOfToday(item), library.mayOpen(today) else { showEpisodesPassedOver(item); return }
                guard today != item else {
                    startPlayback(item, urls: urls, entering: true, fromBeginning: fromBeginning, resumeAt: resumeAt, blind: blind)
                    return
                }
                guard let renewed = try? library.playbackURLs(for: today) else { return }
                startPlayback(today, urls: renewed, entering: true, fromBeginning: fromBeginning,
                              resumeAt: fromBeginning ? nil : resumeAt ?? playback.resumeSeconds(for: item))
            }
            #endif
        }
        catch {
            livePreview.stop()
            library.alertMessage = IPTVLibrary.safeSourceError(error)
        }
    }
    /// What plays joins the recents of the dock: a film, an episode with
    /// its series, and a channel once it has been watched a moment — a
    /// remote that runs through the channels leaves none behind.
    private func rememberInDock(_ item: IPTVItem) {
        dockRecentTask?.cancel()
        dockRecentTask = nil
        guard !item.id.hasPrefix("replay:") else { return }
        if item.kind == .live {
            let session = library.personalSession
            dockRecentTask = Task { @MainActor in
                do { try await Task.sleep(nanoseconds: 15_000_000_000) } catch { return }
                guard !Task.isCancelled, page == .player, playback.playingItem?.id == item.id,
                      library.personalSession == session, library.selectedSourceID == item.sourceID else { return }
                library.visitDock(DockShortcut(item: item))
            }
        } else if item.kind == .movie {
            library.visitDock(DockShortcut(item: item))
        } else if let collection = series, !item.isSeriesCollection {
            library.visitDock(DockShortcut(series: collection, episode: item))
        }
    }
    private func startPlayback(_ item: IPTVItem, urls: [URL], entering: Bool, fromBeginning: Bool, resumeAt: Double? = nil,
                               preview: AVPlayer? = nil, blind: Set<URL> = []) {
        #if os(macOS)
        hostWindow.claimPlayback(playback)
        #endif
        #if os(macOS) || os(tvOS)
        if heldItem != nil { dismissCaseImmediately() }
        #endif
        followEpisode(item)
        if series != nil, let season = seasons.first(where: { $0.episodes.contains { $0.id == item.id } }) {
            seasonNumber = season.number
        }
        page = .player
        // A programme seen again: the channel that played before it asks no more for its programmes.
        if item.id.hasPrefix("replay:") { library.wantProgrammes(for: []) }
        rememberInDock(item)
        // A channel opens as on a television: its picture, bare, under its
        // banner, where Up and Down change channel at once. A film or an
        // episode opens under its commands. VoiceOver keeps them in any case.
        let bare = entering && item.kind == .live && series == nil && !voiceOverEnabled
        // A change of channel keeps the remote where it is: on Suivante, to
        // go on, or in the list.
        if entering { zapSurfing = bare; focusID = bare ? "cinema-controls" : "playpause" }
        #if os(macOS)
        if bare { keyboardPointer = NSEvent.mouseLocation }
        playback.play(item, urls: urls, preview: preview, blind: blind, fromBeginning: fromBeginning, collection: series?.id, resumeAt: resumeAt)
        playback.accountDiagnostic = { [weak library] in await library?.accountDiagnostic(for: item) }
        #else
        playback.play(item, urls: urls, preview: preview, blind: blind, fromBeginning: fromBeginning, collection: series?.id, resumeAt: resumeAt)
        #endif
        if entering && !cinema { toggleCinema() }
        if bare {
            cinemaControls = false
            focusPicture()
        } else {
            #if os(macOS) || os(tvOS)
            // Its commands come with this update: they take the remote after it,
            // on the Mac as on Apple TV — without the hand-off, the first Escape
            // of a film opened from its fiche was swallowed.
            revealPlayerControls(focus: entering)
            #else
            revealPlayerControls()
            #endif
        }
        if item.kind == .live { showZapBanner() }
    }
    private func cancelEntrance() {
        entranceTask?.cancel(); entranceTask = nil
        entranceItem = nil; entranceExpanded = false
    }
    /// The video that was about to begin is given up by its viewer.
    private func giveUpEntrance() {
        let item = entranceItem
        cancelEntrance()
        // To play at once, the fiche of its series was passed over: it shows.
        if let item { showEpisodesPassedOver(item) } else { takeLateSeasons() }
    }
    private func showZapBanner() {
        zapBannerTask?.cancel()
        if !zapBanner { withAnimation(.easeInOut(duration: 0.18)) { zapBanner = true } }
        zapBannerTask = Task { @MainActor in
            do { try await Task.sleep(nanoseconds: patient(4_000_000_000)) } catch { return }
            guard !Task.isCancelled, zapBanner, page == .player else { return }
            withAnimation(.easeOut(duration: 0.22)) { zapBanner = false }
        }
    }
    #if os(macOS) || os(tvOS)
    private func programmeSchedule(for item: IPTVItem, at now: Date) -> PlayerProgrammeSchedule {
        PlayerProgrammeSchedule(library.programmes(for: item, from: now), current: library.currentProgramme(for: item, at: now),
                                now: now, selectedID: programmeSelection)
    }

    private func openProgrammes(details: Bool = false, fromControls: Bool = false) {
        guard let item = playback.playingItem, item.kind == .live, page == .player else { return }
        library.wantProgrammes(for: [item])
        playerControlsTimer.cancel()
        programmeFromControls = fromControls
        programmeSelection = nil
        programmeDetails = details ? library.currentProgramme(for: item) : nil
        programmeSummaryPage = 0
        programmePanel = true
        focusProgrammeControl(PlayerProgrammeBrowser.card)
    }

    private func focusProgrammeControl(_ id: String) {
        focusID = id
        #if os(tvOS)
        holdRemote(on: id) { page == .player && programmePanel && !modalOpen }
        #else
        Task { @MainActor in
            await Task.yield()
            guard page == .player, programmePanel, !modalOpen else { return }
            systemFocus = id
        }
        #endif
    }

    /// The guide gives the remote back to the key that opened it: that of
    /// the programmes of the channel, or that of the commands.
    private func restoreProgrammeGuideFocus() {
        guard page == .player else { return }
        if programmePanel { focusProgrammeControl(PlayerProgrammeBrowser.guide) }
        // A narrow window has no room for that key.
        else { revealPlayerControls(on: playerBarGroups.joined().contains("guide-tv") ? "guide-tv" : "playpause") }
    }

    private func closeProgrammes(toPicture: Bool = false) {
        if programmeDetails != nil && !toPicture {
            programmeDetails = nil
            programmeSummaryPage = 0
            focusProgrammeControl(PlayerProgrammeBrowser.card)
            return
        }
        programmePanel = false
        programmeDetails = nil
        programmeSelection = nil
        if voiceOverEnabled || (programmeFromControls && !toPicture) { revealPlayerControls(on: "player-programmes"); return }
        zapSurfing = true
        cinemaControls = false
        zapBanner = false
        focusID = "cinema-controls"
        focusPicture()
    }

    private func activateProgrammeControl(_ id: String) {
        guard let item = playback.playingItem, programmePanel else { return }
        switch id {
        case PlayerProgrammeBrowser.guide: presentProgrammeGuide(for: item)
        case PlayerProgrammeBrowser.live: closeProgrammes(toPicture: true)
        case PlayerProgrammeBrowser.card:
            if programmeDetails != nil { closeProgrammes() }
            else {
                programmeDetails = programmeSchedule(for: item, at: Date()).selected
                programmeSummaryPage = 0
            }
        default: break
        }
    }

    private var programmeAvailableWidth: CGFloat { max(1, playerWidth - 2 * playerChromeInset) }

    private func moveInProgrammes(_ action: RemoteAction) {
        guard let item = playback.playingItem, programmePanel else { return }
        let id = focusID ?? PlayerProgrammeBrowser.card
        switch action {
        case .back: closeProgrammes()
        case .select: activateProgrammeControl(id)
        case .up: focusProgrammeControl(PlayerProgrammeBrowser.card)
        case .down: if id == PlayerProgrammeBrowser.card { focusProgrammeControl(PlayerProgrammeBrowser.guide) }
        case .left, .right:
            if id != PlayerProgrammeBrowser.card {
                focusProgrammeControl(action == .right ? PlayerProgrammeBrowser.live : PlayerProgrammeBrowser.guide)
            } else if let details = programmeDetails {
                let pages = PlayerProgrammeBrowser.pages(for: details, compact: narrowPlayer, availableWidth: programmeAvailableWidth)
                programmeSummaryPage = min(max(0, programmeSummaryPage + (action == .right ? 1 : -1)), pages.count - 1)
            } else {
                let schedule = programmeSchedule(for: item, at: Date())
                if action == .right, let next = schedule.next { programmeSelection = next.id }
                if action == .left { programmeSelection = schedule.previousID }
            }
        default: break
        }
    }

    private func openCurrentProgrammeDetails() -> Bool {
        guard liveBannerShown, let item = playback.playingItem, library.currentProgramme(for: item) != nil else { return false }
        openProgrammes(details: true)
        return true
    }

    @ViewBuilder private var programmeBrowser: some View {
        if let item = playback.playingItem {
            TimelineView(.periodic(from: .now, by: 30)) { tick in
                GuideProgressReader(progress: library.guideProgress) {
                    PlayerProgrammeBrowser(channel: item.name, logoURL: item.logoURL, schedule: programmeSchedule(for: item, at: tick.date),
                                           status: library.guideStatus, details: programmeDetails, summaryPage: programmeSummaryPage,
                                           availableWidth: programmeAvailableWidth, compact: narrowPlayer, accent: themeAccent, focus: nativeFocus, focusedID: playerFocusedID,
                                           activate: activateProgrammeControl, move: moveInProgrammes)
                }
            }
        }
    }
    #endif

    /// Shown alone when a channel changes while the commands are hidden.
    @ViewBuilder private var liveBanner: some View {
        if let item = playback.playingItem {
            Group {
                #if os(macOS) || os(tvOS)
                TimelineView(.periodic(from: Calendar.current.startOfDay(for: .now), by: 30)) { tick in
                    GuideProgressReader(progress: library.guideProgress) {
                        PlayerChannelBanner(number: visibleSlice.index(of: item.id).map { $0 + 1 },
                                            name: item.name, group: item.group, logoURL: item.logoURL,
                                            favorite: library.isFavorite(item), status: liveBannerStatus,
                                            accent: themeAccent, hints: liveBannerHints, compact: narrowPlayer,
                                            schedule: programmeSchedule(for: item, at: tick.date), guideStatus: library.guideStatus)
                    }
                }
                #else
                PlayerChannelBanner(number: visibleSlice.index(of: item.id).map { $0 + 1 },
                                    name: item.name, group: item.group, logoURL: item.logoURL,
                                    favorite: library.isFavorite(item), status: liveBannerStatus, accent: themeAccent, compact: narrowPlayer)
                #endif
            }
                #if os(tvOS) && FLUX_CATALOG_UI_TESTING
                .background(TVCatalogControlFrameProbe(identifier: "player-banner").allowsHitTesting(false))
                #endif
                .padding(playerChromeInset)
                .allowsHitTesting(false)
        }
    }
    private var liveBannerStatus: PlayerChannelBanner.Status {
        if playback.playbackError != nil { return .failed }
        return playback.opening ? .opening : .live
    }
    /// What the bare picture answers to, written where it is looked at.
    private var liveBannerHints: [PlayerChannelBanner.Hint] {
        #if os(tvOS)
        [.init(symbol: "chevron.up.chevron.down", action: "Chaîne"), .init(symbol: "chevron.left", action: "Liste"),
         .init(symbol: "chevron.right", action: "Programmes"),
         .init(text: "OK", action: playback.playingItem.flatMap { library.currentProgramme(for: $0) } == nil ? "Commandes" : "Détails")]
        #elseif os(macOS)
        [.init(text: "↑ ↓", action: "Chaîne"), .init(text: "←", action: "Liste"), .init(text: "→", action: "Programmes")]
        #else
        []
        #endif
    }
    /// The episode after the one on screen, in the order of its seasons; nil outside a series.
    private var nextEpisodeTarget: IPTVItem? {
        guard series != nil, let item = playback.playingItem else { return nil }
        return nearbyEpisode(item.id, offset: 1)
    }
    // Keep the season order without copying every episode on each countdown tick.
    private func nearbyEpisode(_ id: String, offset: Int) -> IPTVItem? {
        let episodes = seasons.lazy.map(\.episodes).joined()
        guard let current = episodes.firstIndex(where: { $0.id == id }) else { return nil }
        let limit = offset < 0 ? episodes.startIndex : episodes.endIndex
        guard let target = episodes.index(current, offsetBy: offset, limitedBy: limit), target != episodes.endIndex else { return nil }
        return episodes[target]
    }
    private func startNextEpisodeCountdown() {
        nextEpisodeTask?.cancel()
        nextEpisodeCountdown = 10
        nextEpisodeTask = Task { @MainActor in
            while let left = nextEpisodeCountdown, left > 0 {
                try? await Task.sleep(nanoseconds: 1_000_000_000)
                if Task.isCancelled { return }
                nextEpisodeCountdown = left - 1
            }
            if !Task.isCancelled { playNextEpisode() }
        }
    }
    private func cancelNextEpisode() {
        nextEpisodeTask?.cancel(); nextEpisodeTask = nil
        if nextEpisodeCountdown != nil { nextEpisodeCountdown = nil }
    }
    private func playNextEpisode() {
        guard nextEpisodeCountdown != nil else { return }
        cancelNextEpisode()
        guard page == .player, playback.nextEpisodeEnabled, !asksResume,
              let ended = playback.endedItemID, ended == playback.playingItem?.id else { return }
        adjacent(1)
    }
    /// The player is left: an episode counted down behind another page opened
    /// over it, the offer about a season waited for the next title, and the
    /// guide of the channels, no longer drawn, kept every key to itself.
    private func leavePlayer() {
        dockRecentTask?.cancel(); dockRecentTask = nil
        zapBannerTask?.cancel(); zapBannerTask = nil
        cancelNextEpisode()
        dismissEarlierOffer()
        followingEpisode = false
        #if os(macOS) || os(tvOS)
        guideWatchItem = nil
        if programmeGuide != nil { programmeGuide = nil }
        #endif
    }
    /// Started in the middle of a season (David, 9/12): the episodes before it that were never
    /// marked are offered to be marked as watched; once answered, not again for that season.
    private func offerEarlierEpisodes() {
        guard let series, let item = playback.playingItem, item.kind != .live,
              let season = seasons.first(where: { $0.episodes.contains { $0.id == item.id } }),
              let index = season.episodes.firstIndex(where: { $0.id == item.id }), index > 0 else { return }
        let key = "fluxiptv.earlierEpisodes.\(series.id).\(season.number)"
        guard !PersonalProfileStorage.defaults.bool(forKey: key) else { return }
        let unseen = season.episodes[..<index].filter { playback.history.entries[$0.id]?.completed != true }.map(\.id)
        guard !unseen.isEmpty else { return }
        earlierOffer = EarlierEpisodesOffer(session: library.personalSession, ids: unseen, key: key)
        earlierOfferTask?.cancel()
        earlierOfferTask = Task { @MainActor in
            try? await Task.sleep(nanoseconds: patient(12_000_000_000))
            if !Task.isCancelled { earlierOffer = nil }
        }
    }
    private func acceptEarlierOffer() {
        guard let offer = earlierOffer, offer.session == library.personalSession else { return }
        // Keep undo positions and persist the entire answer in one write.
        let ids = Set(offer.ids)
        var marked = ViewingHistory()
        marked.restoreEntries(ids, from: playback.history)
        for id in offer.ids { marked.markWatched(id: id) }
        playback.restoreHistoryEntries(ids, from: marked)
        PersonalProfileStorage.defaults.set(true, forKey: offer.key)
        dismissEarlierOffer()
    }
    private func ignoreEarlierOffer() {
        if let offer = earlierOffer, offer.session == library.personalSession {
            PersonalProfileStorage.defaults.set(true, forKey: offer.key)
        }
        dismissEarlierOffer()
    }
    private func dismissEarlierOffer() {
        earlierOfferTask?.cancel(); earlierOfferTask = nil
        if earlierOffer != nil { earlierOffer = nil }
    }
    /// What OK does on the bare picture of a television, written on the key it does it with.
    @ViewBuilder private var okSign: some View {
        #if os(tvOS)
        Text(verbatim: "OK").font(Desk.font(.caption2, .bold))
            .padding(.horizontal, Desk.pt(6)).padding(.vertical, Desk.pt(2))
            .overlay(Capsule().stroke(.white.opacity(0.7), lineWidth: 1))
        #endif
    }
    private func earlierOfferCard(_ offer: EarlierEpisodesOffer) -> some View {
        VStack(alignment: .leading, spacing: Desk.pt(10)) {
            Text(verbatim: InterfaceLanguage.text("Marquer les épisodes précédents comme vus ?"))
                .font(Desk.font(.headline, .semibold))
            Text(verbatim: InterfaceLanguage.format("Épisodes précédents non vus : %@", String(offer.ids.count)))
                .font(Desk.font(.callout)).foregroundStyle(.secondary)
            HStack(spacing: Desk.pt(10)) {
                Button { acceptEarlierOffer() } label: {
                    HStack(spacing: Desk.pt(6)) { okSign; Label(InterfaceLanguage.text("Marquer comme vus"), systemImage: "checkmark.circle.fill") }
                }
                Button(role: .cancel) { ignoreEarlierOffer() } label: { Label(InterfaceLanguage.text("Ignorer"), systemImage: "xmark") }
            }
        }
        .padding(Desk.pt(16))
        .frame(maxWidth: Desk.pt(440), alignment: .leading)
        .fluxWindow(radius: Desk.pt(16))
    }
    private func nextEpisodeCard(seconds: Int, next: IPTVItem) -> some View {
        VStack(alignment: .leading, spacing: Desk.pt(10)) {
            Text(verbatim: String(format: InterfaceLanguage.text("Épisode suivant dans %@ s"), "\(seconds)"))
                .font(Desk.font(.headline, .semibold))
            Text(verbatim: next.name).font(Desk.font(.callout)).foregroundStyle(.secondary).lineLimit(2)
            HStack(spacing: Desk.pt(10)) {
                Button { playNextEpisode() } label: {
                    HStack(spacing: Desk.pt(6)) { okSign; Label(InterfaceLanguage.text("Lire maintenant"), systemImage: "forward.end.fill") }
                }
                Button(role: .cancel) { cancelNextEpisode() } label: { Label(InterfaceLanguage.text("Annuler"), systemImage: "xmark") }
            }
        }
        .padding(Desk.pt(16))
        .frame(maxWidth: Desk.pt(420), alignment: .leading)
        .fluxWindow(radius: Desk.pt(16))
        #if os(tvOS)
        .focusSection()
        #endif
    }
    /// The provider may have given other numbers to the episodes since they show, as while one
    /// of them played: an episode goes by that of today, the only one that opens for a child.
    /// What it changes nothing of: the seasons beside the picture follow when it begins.
    /// nil: it is no longer there, and its number is another episode's.
    private func episodeOfToday(_ episode: IPTVItem) -> IPTVItem? {
        guard series != nil else { return episode }
        let episodes = seasonsOfToday.lazy.map(\.episodes).joined()
        // Its season and its place in it say which it is: the number that its provider gave it
        // may have gone to another episode since.
        func isIt(_ other: IPTVItem) -> Bool {
            (episode.episodeNumber == nil || other.episodeNumber == nil || other.episodeNumber == episode.episodeNumber)
                && (episode.seasonNumber == nil || other.seasonNumber == nil || other.seasonNumber == episode.seasonNumber)
        }
        // Under the same number, its provider may have changed its file.
        if let same = episodes.first(where: { $0.id == episode.id }), isIt(same) { return same }
        if let number = episode.episodeNumber,
           let moved = episodes.first(where: { $0.episodeNumber == number && $0.seasonNumber == episode.seasonNumber }) { return moved }
        // None known today: it is asked for as it is, and its provider answers. Known, and not
        // among them: gone.
        return episodes.isEmpty ? episode : nil
    }
    /// The seasons of the series as its provider gives them today: those that came late, or those known.
    private var seasonsOfToday: [IPTVSeason] { lateSeasons.isEmpty ? series.map { library.knownSeasons(of: $0) } ?? [] : lateSeasons }
    /// An episode begins that the seasons beside the picture do not hold: those of today, which
    /// hold it, take their place. Not before: the episode that plays keeps its own until then.
    private func followEpisode(_ item: IPTVItem) {
        // The same number for another episode in those that show: they are no longer those of today.
        guard series != nil, !seasons.contains(where: { $0.episodes.contains(item) }) else { return }
        let today = seasonsOfToday
        guard let season = today.first(where: { $0.episodes.contains { $0.id == item.id } }) else { return }
        seasons = today; lateSeasons = []; seasonNumber = season.number
    }
    private func adjacent(_ delta: Int) {
        guard let item = playback.playingItem else { return }
        let target: IPTVItem
        if series != nil {
            guard let episode = nearbyEpisode(item.id, offset: delta), let today = episodeOfToday(episode) else { return }
            target = today
        } else {
            guard let i=visibleSlice.index(of:item.id),visible.indices.contains(i+delta),!visible[i+delta].isSeriesCollection else{return}
            target=visible[i+delta]
        }
        playItem(target, following: series != nil)
    }
    private func stopOwnedPlayback() {
        #if os(macOS)
        guard hostWindow.releasePlayback(playback) else { return }
        #endif
        playback.stop()
    }
    private func home() {
        resumeClosing = nil
        leavePlayer()
        playerControlsTimer.cancel()
        seriesTask?.cancel()
        seriesTask = nil
        cancelEntrance()
        dismissCaseImmediately()
        if cinema { toggleCinema(restoringPreviousWindow: true) }
        // Browsing another window must not stop the shared player.
        if page == .player { stopOwnedPlayback() }
        page = .catalogue
        series = nil
        seasons = []
        seasonNumber = nil
        episodesLoading = false
        episodesFailed = false
        seriesRequest = UUID()
        focusID = "tab-\(library.contentKind.rawValue)"
    }
    private func back() {
        if homeOpens, returnsHome() { return }
        cancelShortcut()
        if entranceItem != nil { giveUpEntrance(); return }
        if page == .player, playerSettings != nil { closePlayerSettings(); return }
        #if os(macOS) || os(tvOS)
        // An open folder of the dock closes first.
        // In a folder opened inside another, Back first returns to that one.
        if dockFan != nil { if !stepFanBack() { closeDockFan() }; return }
        #endif
        #if os(macOS) || os(tvOS)
        if programmeGuide != nil {
            if !overGuide.handle(.back) { programmeGuide = nil }
            return
        }
        if page == .player, programmePanel { closeProgrammes(); return }
        #endif
        if page == .player, playerTracks { closePlayerTracks(); return }
        if page == .player, zapListVisible { closeZapList(); return }
        if nextEpisodeCountdown != nil { cancelNextEpisode(); return }
        if page == .player, earlierOffer != nil { ignoreEarlierOffer(); return }
        if heldItem != nil {putCaseBack();return}
        switch page {
        case .player: stopPlayback()
        case .series:
            #if os(macOS) || os(tvOS)
            if returnsHome() { return }
            #endif
            let previous = series?.id
            home()
            let target = catalogueReturnID(previous)
            focusID = target
            #if os(tvOS)
            if visibleSlice.item(id: target) != nil { focusWhenBackOnScreen(target) }
            else { handDeskFocus(to: target) }
            #endif
        case .settings:
            leaveSettings()
        case .catalogue:
            // A Back during restored-search filtering must stay closed when
            // those results arrive; the saved query itself remains unchanged.
            cancelBrowsingRestore()
            #if os(macOS) || os(tvOS)
            deskBack()
            #else
            if showingSearch { showingSearch = false; searchFocus = false }
            else { focusID = "tab-\(library.contentKind.rawValue)" }
            #endif
        case .home:
            #if os(macOS) || os(tvOS)
            // From a tile, or from the guide, the bar; nothing is behind it.
            if let from = focusID, homePart(of: from) != .bar, let icon = homeEntry(of: .bar, from: from) {
                #if os(tvOS)
                handEdge(to: icon)
                #else
                focusID = icon; systemFocus = icon
                #endif
            }
            #endif
        }
    }
    private func stopPlayback() {
        guard page == .player else { return }
        leavePlayer()
        playerControlsTimer.cancel()
        if cinema { toggleCinema(restoringPreviousWindow: true) }
        let lastItem = playback.playingItem
        #if os(macOS) || os(tvOS)
        let homeWaited = homeWaits
        #endif
        stopOwnedPlayback()
        page = series == nil ? .catalogue : .series
        if let collection = series {
            // What its provider said meanwhile, when the episode left is in it.
            if let lastItem, lateSeasons.contains(where: { $0.episodes.contains { $0.id == lastItem.id } }) { seasons = lateSeasons }
            lateSeasons = []
            // The season of the episode left, which another one may have begun.
            let left = lastItem.flatMap { item in seasons.first { $0.episodes.contains { $0.id == item.id } } }
            if let season=left ?? seasons.first(where:{$0.number == seasonNumber}) ?? seasons.first {showSeason(season,episodeID:lastItem?.id, returning: usesDesk)}
            else {loadSeries(collection)}
        }
        else if let item = lastItem, item.kind == .movie { showCase(item, returning: usesDesk) }
        else {
            #if os(macOS)
            if lastItem?.kind == .live { remoteNavigationActive = livePlayerOpenedWithKeyboard }
            #endif
            #if os(macOS) || os(tvOS)
            if returnsHome(waited: homeWaited) { return }
            #endif
            focusID = lastItem?.id ?? "tab-\(library.contentKind.rawValue)"
            #if os(tvOS)
            if let item = lastItem, visibleSlice.item(id: item.id) != nil { focusWhenBackOnScreen(item.id) }
            // Another category was browsed from the stream and the channel
            // is not in it: the remote goes to the content all the same.
            else { restoreBrowsingContext() }
            #endif
        }
    }
    private func toggleCinema(restoringPreviousWindow: Bool = false) {
        #if !os(tvOS)
        guard page == .player else { return }
        #if os(macOS)
        if cinema {
            if !restoringPreviousWindow || !wasFullscreen { hostWindow.setFullScreen(false) }
            cinema = false
        } else if NSApp.keyWindow != nil, hostWindow.window != nil {
            wasFullscreen = hostWindow.isFullScreen; cinema = true
            hostWindow.setFullScreen(true)
        }
        #else
        cinema.toggle()
        #endif
        if !restoringPreviousWindow {
            focusID = "player-full"
            revealPlayerControls()
        }
        #endif
    }
    private var focusRows: [[String]] {
        if library.sources.isEmpty { return [["add-source"]] }
        var rows: [[String]] = []
        if page != .player && !cinema && !usesDesk {
            if compactNavigation {
                rows.append(["navigation-more"])
            } else {
            #if os(tvOS)
                rows.append(["sources", "lists", "settings"])
            #else
                rows.append(["sources", "remote"] + (library.contentKind != .live || (browserHeight < 580 && !liveSidebarVisible) ? ["lists"] : []) + ["settings"])
            #endif
            }
            rows.append(["tab-live", "tab-movie", "tab-series", "search"])
        }
        switch page {
        case .settings, .home: break
        case .catalogue where usesDesk:
            // Rows above the grid, from the controls along the top of the
            // window. The navigation column, the actions beside the preview
            // and the dock have their own zones.
            var toolbar: [String] = deskHeaderIDs
            toolbar.append(DeskZone.searchID)
            toolbar += favoriteListKeys
            toolbar.append("catalog-axis")
            if library.selectedSourceID != nil && !library.isLoading { toolbar.append("reload") }
            rows.append(toolbar)
            if library.credentialIssue != nil { rows.append(["reconnect-source"]) }
            if visible.isEmpty && library.credentialIssue == nil && library.contentKind == .live && !library.searchScreen {
                rows.append(["live-reset"])
            }
        case .catalogue:
            rows.append(["catalog-axis"] + (library.selectedSourceID != nil && !library.isLoading ? ["reload"] : []))
            if library.credentialIssue != nil { rows.append(["reconnect-source"]) }
            if library.contentKind == .live {
                #if os(tvOS)
                rows.append(televisionScopeIDs)
                #else
                if !liveSidebarVisible { rows.append(browserHeight < 580 ? ["countries", "categories"] : ["countries", "categories", "favorites-quick", "lists"]) }
                #endif
                if visible.isEmpty && !library.sources.isEmpty && library.credentialIssue == nil { rows.append(["live-reset"]) }
            } else {
                rows.append(["group-all", "categories"] + (library.contentKind == .movie ? ["continue-only"] : []) + (library.sources.isEmpty ? [] : ["favorites-quick"]))
            }
            if library.sources.isEmpty { rows.append(["add-source"]) }
            else if !visible.isEmpty {
                if !televisionLayout, library.contentKind == .live, let item = previewItem, visibleSlice.index(of: item.id) != nil {
                    rows.append(["live-watch"] + (!compactNavigation && browserHeight >= 580 ? ["live-favorite"] : []) + (!livePreview.hasActiveDecoder ? [] : ["live-preview-mute"]))
                }
            }
        case .series:
            rows += [["series-back", "series-favorite"]]
            if episodesFailed { rows.append(["series-retry"]) }
            else {
                for start in stride(from:0,to:seasons.count,by:max(1,columns)) {
                    rows.append(seasons[start..<min(seasons.count,start+max(1,columns))].map(SeriesSeasonShelf.focusID))
                }
            }
        case .player:
            if playerTracks { rows += playerTrackRows }
            else if playerControlsVisible {
                #if os(tvOS)
                rows.append(["player-back"] + (playback.playingItem?.kind == .live ? ["player-programmes"] : []))
                #elseif os(macOS)
                rows.append(["player-back"] + (playback.playingItem?.kind == .live ? ["player-programmes"] : []) + ["player-full"])
                #else
                rows.append(["player-back", "player-full"])
                #endif
                rows.append(playerBarIDs)
            } else { rows.append(["cinema-controls"]) }
        }
        return rows
    }
    /// `time`, in seconds of `systemUptime`, is when the press counts as
    /// made: the keys of a bench give the time their scenario sets.
    private func dispatch(_ action: RemoteAction, held: Bool = false, at time: Double? = nil) {
        if entranceItem != nil {
            if action == .back || action == .home { giveUpEntrance() }
            return
        }
        #if os(macOS) || os(tvOS)
        if programmeGuide != nil {
            _ = overGuide.handle(action)
            return
        }
        #endif
        guard !remoteBlocked else { return }
        #if os(macOS) || os(tvOS)
        if page == .catalogue, library.contentKind == .live, showingLiveGuide,
           !library.searchScreen, !favoritesMode, guideController.active {
            if guideController.handle(action) { return }
        }
        #endif
        #if !os(tvOS)
        remoteNavigationActive = true
        #endif
        #if os(macOS)
        // Every arrow counts, wherever it goes: a run of presses stops at
        // an edge, and the press that follows a pause goes beyond it.
        let fresh = [.up, .down, .left, .right].contains(action)
            && cadence.press(at: time ?? ProcessInfo.processInfo.systemUptime, held: held)
        #endif
        if heldItem != nil {
            caseRemoteEvent=MediaDetailRemoteEvent(action:action)
            return
        }
        #if os(macOS) || os(tvOS)
        if zoneMode { handleZones(action); return }
        #endif
        // The settings are worked with the pointer or the remote of a
        // television: the keys of the player wait under them, and none of
        // them changes channel behind the panels.
        if page == .player, playerSettings != nil {
            if action == .back || action == .home { closePlayerSettings() }
            else if action == .playPause { playback.togglePause() }
            return
        }
        #if os(macOS) || os(tvOS)
        if page == .player, programmePanel { moveInProgrammes(action); return }
        if page == .player, !playerControlsVisible, !playerCovered, zapListAvailable, !zapEpisodes {
            if action == .right { openProgrammes(); return }
            if action == .select && openCurrentProgrammeDetails() { return }
        }
        #endif
        if page == .player, zapListVisible { handleZapList(action); return }
        // In live television a jump back has no meaning: Left and OK bring the
        // channel list, Up and Down keep changing channel directly.
        // The cards over the end of an episode answer OK on the bare picture (David, 9/12).
        if page == .player, !playerControlsVisible, !playerCovered, action == .select {
            if nextEpisodeCountdown != nil { playNextEpisode(); return }
            if earlierOffer != nil { acceptEarlierOffer(); return }
        }
        if page == .player, !playerControlsVisible, zapListAvailable, !zapEpisodes, action == .left || action == .select {
            openZapList(keyboard: true); return
        }
        if page == .player && !playerControlsVisible {
            // A television changes channel under its banner alone: the
            // commands stay away, and Up and Down go on.
            if series == nil, playback.playingItem?.kind == .live, action == .up || action == .down {
                zapSurfing = true
                adjacent(action == .up ? 1 : -1)
                // At an end of the list the banner says which channel this is.
                showZapBanner()
                return
            }
            switch action {
            case .left: playback.skip(seconds: -Double(playback.settings.skipSeconds))
            case .right: playback.skip(seconds: Double(playback.settings.skipSeconds))
            default: break
            }
            if [.left, .right, .up, .down, .select].contains(action) {
                revealPlayerControls(focus: true)
                return
            }
        }
        #if os(macOS)
        if page == .settings, settingsKeyboard(action, fresh: fresh) { return }
        #endif
        switch action {
        case .up, .down, .left, .right:
            #if os(macOS)
            // Rows scroll under a still pointer during keyboard navigation;
            // remember where it rests so that only a real move selects a row.
            keyboardPointer = NSEvent.mouseLocation
            focusID = deskMove(action, fresh: fresh)
            #elseif os(tvOS)
            if let target = deskMove(action, fresh: !held), target != focusID { handEdge(to: target) }
            #else
            if let item = FluxDockItem(focusID: focusID ?? ""), touchDockVisible || page == .home {
                let ids = FluxDockItem.order(from: dockOrder).map(\.focusID)
                if action == dockPosition.inward, let target = previewID, visibleSlice.item(id: target) != nil {
                    focusID = target
                } else {
                    focusID = FluxDockNavigation.move(from: item.focusID, action: action, position: dockPosition,
                        dockIDs: ids, preferredDockID: currentDockID, entryID: previewID) { current, _ in current }
                }
            } else if action == .down, focusID == "catalog-axis", let id = previewID ?? catalogAxisReturnID,
                      visibleSlice.item(id: id) != nil { focusID = id }
            else if page == .catalogue, library.contentKind == .live, catalogScrollAxis == .vertical {
                focusID = LiveTVNavigation.move(from: focusID, action: action, channels: visibleSlice,
                                               columns: columns, sidebarIDs: liveSidebarVisible ? liveSidebarIDs : [],
                                               preferredSidebarID: liveScopeID, preferredChannelID: previewID, prefix: focusRows)
            }
            else if page == .catalogue { focusID=visibleSlice.move(from:focusID,action:action,prefix:focusRows,columns:columns,horizontalRows:catalogHorizontalSpan) }
            else { focusID = RemoteNavigation.move(from: focusID, action: action, rows: focusRows) }
            #endif
        case .select: activateFocus()
        case .back: back()
        case .home:
            #if os(macOS) || os(tvOS)
            showHome()
            #else
            home()
            #endif
        case .search:
            #if os(macOS) || os(tvOS)
            dockAction(.search)
            #else
            search()
            #endif
        case .playPause:
            #if os(tvOS)
            // Outside the player, Lecture/Pause walks the zones of the screen.
            if page != .player, cycleZone(forward: true) { break }
            #endif
            if page == .player {
                // A pause is told by the commands, on their key.
                #if os(tvOS)
                if !playerControlsVisible, !playerCovered { revealPlayerControls(focus: true) }
                #endif
                zapSurfing = false
                playback.togglePause()
            }
            else if page == .series {activateFocus()}
            else if let item = visibleSlice.item(id:focusID) { openItem(item) }
        case .rewind: playback.skip(seconds: -Double(playback.settings.skipSeconds))
        case .forward: playback.skip(seconds: Double(playback.settings.skipSeconds))
        case .previous: adjacent(-1)
        case .next: adjacent(1)
        case .fullscreen: toggleCinema()
        case .volumeUp: playback.adjustVolume(0.1)
        case .volumeDown: playback.adjustVolume(-0.1)
        case .mute: playback.toggleMute()
        case .options:
            if page == .player { presentSettings() }
            else if let item = focusedTitle { itemOptions = item }
            else { presentLists() }
        }
        if page == .player { revealPlayerControls() }
    }
    /// The title that the remote or the keys are on.
    private var focusedTitle: IPTVItem? {
        #if os(macOS) || os(tvOS)
        if showsHome { return homeSelectedTile?.item }
        #endif
        return visibleSlice.item(id: focusID) ?? (page == .series ? series : nil)
    }
    private func activateFocus() {
        guard let id = focusID else { focusID = focusRows.first?.first; return }
        #if os(macOS) || os(tvOS)
        if deskActivate(id) { return }
        if entersGridFromScope(id) {
            if id.hasPrefix("live-category-") { toggleCategory(String(id.dropFirst("live-category-".count))) }
            else if id.hasPrefix("live-preset-") { selectLivePreset(String(id.dropFirst("live-preset-".count))) }
            else if id == "group-all" { showAllCatalog() }
            else if id == "continue-only" { toggleResumeFilter() }
            requestColumnGridEntry()
            return
        }
        #endif
        if page == .catalogue, let item = visibleSlice.item(id:id) { openItem(item); return }
        if id.hasPrefix("tab-"), let kind = IPTVMediaKind(rawValue: String(id.dropFirst(4))) { changeKind(kind); return }
        if page == .series,id.hasPrefix("season-"),let n=Int(id.dropFirst(7)),let season=seasons.first(where:{$0.number == n}) {showSeason(season);return}
        if id.hasPrefix("live-category-") { selectLiveGroup(String(id.dropFirst("live-category-".count))); return }
        if id.hasPrefix("live-preset-") { selectLivePreset(String(id.dropFirst("live-preset-".count))); return }
        if id == "group-all" { showAllCatalog(); return }
        if id.hasPrefix("group-") { group = String(id.dropFirst(6)); return }
        if id.hasPrefix("track-audio-") { playback.selectAudioTrack(String(id.dropFirst("track-audio-".count))); return }
        if id.hasPrefix("track-sub-") {
            let track = String(id.dropFirst("track-sub-".count))
            playback.selectSubtitleTrack(track == "off" ? nil : track); return
        }
        switch id {
        #if os(macOS) || os(tvOS)
        case "player-programmes": openProgrammes(fromControls: true)
        #endif
        case PlayerTracks.buttonID: openPlayerTracks()
        case PlayerTracks.closeID: closePlayerTracks()
        case "favorite-toggle":
            if let item = playerFavorite {
                chooseFavorites(item, episode: item.isSeriesCollection ? playback.playingItem : nil)
            }
        case "zap-list": if zapListVisible { closeZapList() } else { openZapList(keyboard: remoteNavigationActive, fromKey: true) }
        case "guide-tv":
            presentProgrammeGuide(for: playback.playingItem)
        case "live-watch": if let item = previewItem { playItem(item) }
        case "live-favorite": if let item = previewItem { chooseFavorites(item) }
        case "live-preview-mute": livePreview.toggleMuted()
        case "navigation-more": showingNavigationMenu = true
        case "live-manage-lists": presentLists()
        case "live-reset": showAllCatalog()
        case "catalog-axis": toggleCatalogAxis()
        case "hero-play": if let item=previewItem { openItem(item) }
        case "hero-favorite": if let item=previewItem { chooseFavorites(item) }
        case "sources": presentSources()
        case "search": search()
        case "remote": showRemote.toggle()
        case "lists", "tab-favorites": presentLists()
        case "categories": showingGroups = true
        case "countries": presentCountries()
        case "continue-only": toggleResumeFilter()
        case "favorites-quick":
            if library.contentKind == .live {
                toggleLiveFavorites()
            } else { toggleQuickFavorites() }
        case "volume-down": playback.adjustVolume(-0.1)
        case "volume-up": playback.adjustVolume(0.1)
        case "mute": playback.toggleMute()
        case "reconnect-source": if let source = library.selectedSource { presentEditSource(source) }
        case "reload": library.reloadSelected()
        case "add-source": presentAddSource()
        case "series-back", "player-back": back()
        case "stop": stopPlayback()
        case "cinema-controls": revealPlayerControls(focus: true)
        case "hide-controls": hidePlayerControls()
        case "exit-full": toggleCinema()
        case "series-favorite": itemOptions = series
        case "series-retry": if let series { loadSeries(series) }
        case "player-full": toggleCinema()
        case "previous": adjacent(-1)
        case "next": adjacent(1)
        case "live-edge": playback.goLive()
        case "rewind": playback.skip(seconds: -Double(playback.settings.skipSeconds))
        case "forward": playback.skip(seconds: Double(playback.settings.skipSeconds))
        case "playpause": playback.togglePause()
        case "engine", "settings": presentSettings()
        default: if cinema { playback.togglePause() }
        }
    }
}

/// The window of the application. It owns the focus of the system and
/// nothing else: a move of the remote changes that focus, which rebuilds
/// the view that owns it. The screen under it is rebuilt by its own state.
struct ContentView: View {
    @FocusState private var focus: String?
    @State private var relay = FluxFocusRelay()
    private let screen: (FocusState<String?>.Binding, FluxFocusRelay) -> FluxScreen

    #if FLUX_CATALOG_UI_TESTING
    /// The parameters of a fixture, handed to the screen as they are.
    init(fixtureSelection: IPTVItem? = nil, fixtureSeasons: [IPTVSeason] = [], fixtureOpenSeason: Int? = nil, fixtureEpisodeID: String? = nil,
         fixtureOpenItem: Bool = false, fixtureSearchSubmission: String? = nil, fixtureSearchObservation: ((CatalogSearchFocusSnapshot) -> Void)? = nil,
         fixtureOpenCountries: Bool = false, fixtureRestoreBrowsing: Bool = false, fixtureSettingsPage: PlaybackSettingsView.Page? = nil,
         fixtureFavorites: Bool = false, fixtureHome: Bool = false, fixturePlayerSettings: Bool = false, fixtureZone: DeskZone? = nil,
         fixtureActions: [RemoteAction] = [], fixtureZapList: Bool = false, fixtureAddSource: Bool = false, fixtureLists: Bool = false,
         fixturePlayer: Bool = false, fixtureHoldsControls: Bool = false, fixtureTracksPanel: Bool = false, fixtureBanner: Bool = false, fixtureUsesRealVideo: Bool = false,
         fixtureStudio: StudioShelf? = nil, fixtureStudioStart: String? = nil, fixtureLiveGuide: Bool = false) {
        screen = { focus, relay in
            FluxScreen(nativeFocus: focus, focusRelay: relay, fixtureSelection: fixtureSelection, fixtureSeasons: fixtureSeasons, fixtureOpenSeason: fixtureOpenSeason,
                       fixtureEpisodeID: fixtureEpisodeID, fixtureOpenItem: fixtureOpenItem, fixtureSearchSubmission: fixtureSearchSubmission,
                       fixtureSearchObservation: fixtureSearchObservation, fixtureOpenCountries: fixtureOpenCountries,
                       fixtureRestoreBrowsing: fixtureRestoreBrowsing, fixtureSettingsPage: fixtureSettingsPage, fixtureFavorites: fixtureFavorites,
                       fixtureHome: fixtureHome, fixturePlayerSettings: fixturePlayerSettings, fixtureZone: fixtureZone, fixtureActions: fixtureActions,
                       fixtureZapList: fixtureZapList, fixtureAddSource: fixtureAddSource, fixtureLists: fixtureLists, fixturePlayer: fixturePlayer,
                       fixtureHoldsControls: fixtureHoldsControls, fixtureTracksPanel: fixtureTracksPanel, fixtureBanner: fixtureBanner, fixtureUsesRealVideo: fixtureUsesRealVideo,
                       fixtureStudio: fixtureStudio, fixtureStudioStart: fixtureStudioStart, fixtureLiveGuide: fixtureLiveGuide)
        }
    }
    #else
    init() { screen = { FluxScreen(nativeFocus: $0, focusRelay: $1) } }
    #endif

    var body: some View {
        #if os(macOS)
        // The window says its size: the desk is drawn at the share of a
        // television's screen that it is.
        GeometryReader { geometry in
            screen($focus, relay).equatable()
                .onChange(of: focus) { _, id in relay.moved?(id) }
                .onChange(of: geometry.size, initial: true) { _, size in
                    let scale = DeskScale.fitting(size)
                    if DeskScale.shared.value != scale { DeskScale.shared.value = scale }
                }
        }
        #else
        screen($focus, relay).equatable()
            .onChange(of: focus) { _, id in relay.moved?(id) }
        #endif
    }
}

extension View {
    /// `quiet`: one of many in a list, which says where it stands only while
    /// the pointer is the remote.
    @ViewBuilder func fluxFocus(_ binding: FocusState<String?>.Binding, id: String, quiet: Bool = false) -> some View {
        #if os(tvOS)
        // The label owns its native parallax. Disabling focus effects here
        // would also disable that hover effect throughout the label.
        self.focused(binding, equals: id).fluxPointerTarget(id, binding, quiet: quiet)
        #else
        // Every focusable control draws its own highlight; the system ring
        // would add a rectangle around rounded cards and rows.
        self.focusable().focused(binding, equals: id).focusEffectDisabled()
        #endif
    }
}

#if os(tvOS)
private extension View {
    func fluxExit(_ enabled: Bool, action: @escaping () -> Void) -> some View {
        // Keep the catalogue's structural identity when focus leaves a tab.
        // A conditional wrapper remounts its controls during restoration and
        // lets the native engine fall back to Pays. A nil action keeps Menu
        // available to the system without replacing the catalogue subtree.
        self.onExitCommand(perform: enabled ? action : nil)
    }
}
#endif


private extension View {
    @ViewBuilder func fluxHelp(_ title: String) -> some View {
        #if os(macOS)
        self.help(title)
        #else
        self
        #endif
    }
}

#if os(macOS) || os(tvOS)
// MARK: - Desk layout (Mac): dock, screens and panels drawn in the window

extension FluxScreen {
    private var themeSecond: Color {
        let p = theme.palette.second
        return Color(red: p.x, green: p.y, blue: p.z)
    }
    /// The home screen is the bar itself, in the middle of the window.
    var showsHome: Bool { page == .home && !library.sources.isEmpty }
    /// A title was opened from a tile of the home screen, which waits under it.
    private var homeWaits: Bool {
        homeReturn != nil && !library.sources.isEmpty && (homeOpens || heldItem != nil || asksResume || page == .player || page == .series)
    }
    /// The screen in front, whose look is shown: its pictures and the theme
    /// of its dock.
    var currentSpace: FluxSpace {
        FluxSpace.current(home: showsHome, settings: page == .settings, searching: library.searchScreen,
                          favorites: favoritesMode, kind: library.contentKind)
    }
    private var dockVisible: Bool {
        page != .player && !cinema && entranceItem == nil && !showsHome && !homeWaits && (dockShown || shortcutDockVisible)
            && (heldItem == nil || caseReleasing)
    }
    /// A fiche, the lists of a title or a message stand above the screen. A
    /// pointer cannot reach what is under them; on a television nothing under
    /// them takes the focus of the remote either.
    private var deskCovered: Bool { panelCovers || loadingCovers }
    private var panelCovers: Bool {
        (heldItem != nil && !caseReleasing) || itemOptions != nil || displayPanel || personalItem != nil || library.alertMessage != nil || guideOverScreen
    }
    /// The guide of every channel, above another screen than the player.
    private var guideOverScreen: Bool { programmeGuide != nil && page != .player }
    private var dockAlignment: Alignment {
        switch dockPosition {
        case .bottom: .bottom
        case .top: .top
        case .leading: .leading
        case .trailing: .trailing
        }
    }
    private var dockEdge: Edge.Set {
        switch dockPosition {
        case .bottom: .bottom
        case .top: .top
        case .leading: .leading
        case .trailing: .trailing
        }
    }
    // A detail sheet can take the remote without changing the catalogue below it.
    private var deskReservesDock: Bool { dockShown || shortcutDockVisible }
    private var sideDock: Bool { deskReservesDock && dockPosition.isVertical }
    private var catalogueSideInsets: EdgeInsets {
        guard deskReservesDock && dockPosition != .bottom else {
            return EdgeInsets(top: 0, leading: Desk.pt(6), bottom: 0, trailing: Desk.pt(6))
        }
        return EdgeInsets(top: 0, leading: 0, bottom: 0, trailing: 0)
    }

    /// The film or the series whose banner and picture the screen shows:
    /// the title selected in a catalogue of films or series, or the series
    /// whose seasons are shown.
    var selectionTitle: IPTVItem? {
        // A film or a series of the shelf of the home screen.
        guard !showsHome else { return homeSelectedTile?.item.flatMap { $0.kind == .live ? nil : $0 } }
        switch page {
        case .series: return series
        case .catalogue:
            guard library.contentKind != .live, let item = visibleSlice.item(id: previewID),
                  item.kind != .live else { return nil }
            return item
        case .home, .player, .settings: return nil
        }
    }
    private var dockInsets: EdgeInsets {
        guard deskReservesDock else { return EdgeInsets() }
        switch dockPosition {
        case .bottom: return EdgeInsets(top: Desk.tv(6), leading: 0, bottom: FluxDockMetrics.thickness(.bottom), trailing: 0)
        case .top: return EdgeInsets(top: FluxDockMetrics.thickness(.top), leading: 0, bottom: 0, trailing: 0)
        case .leading: return EdgeInsets(top: 0, leading: deskDockInset, bottom: 0, trailing: 0)
        case .trailing: return EdgeInsets(top: 0, leading: 0, bottom: 0, trailing: deskDockInset)
        }
    }
    private var dockSelection: Set<FluxDockItem> {
        var result: Set<FluxDockItem> = []
        if let current = FluxDockItem(focusID: currentDockID) { result.insert(current) }
        return result
    }
    private var fichePresented: Bool { heldItem != nil && caseExpanded }

    func deskPane(reader: ScrollViewProxy) -> some View {
        ZStack {
            // The selected film or series, handed to what shows its details
            // and its picture; it follows the selection without the screen.
            FluxBrowseReader(selection: browse) {
                SelectionFollower(item: selectionTitle, stage: selectionStage, pictures: artworkEnabled,
                                  resolve: { [library] item in await library.info(for: item) },
                                  known: { [library] item in library.knownInfo(for: item) },
                                  warm: { [library] item in library.warmInfoNeighbors(of: item) })
            }
            #if FLUX_CATALOG_UI_TESTING
            SelectionStageProbe(picture: selectionStage.backdrop)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            #endif
            if showsHome || homeWaits { deskHomeInPlace }
            if screens.placesCatalogue(shown: showsCatalogue, covered: catalogueWaits) { deskCatalogueInPlace }
            if page == .settings || page == .series && heldItem?.isSeriesCollection != true { deskPlaced(deskPage, shown: !asksOverSeries) }
            if dockVisible, dockFan != nil, !loadingCovers { dockFanVeil }
            if deskReservesDock, page != .player, !showsHome, !homeWaits, !cinema, entranceItem == nil {
                deskDock
                    // The dock stays where it is under a fiche, so that nothing
                    // moves when the fiche closes, but a fiche that lets its
                    // decor through must not let the dock through: it fades
                    // with the opening of the fiche and returns with its closing.
                    .opacity(fichePresented || loadingCovers || guideOverScreen ? 0 : 1)
                    .allowsHitTesting(!deskCovered && !caseReleasing)
                    .accessibilityHidden(deskCovered || caseReleasing)
                    #if os(tvOS)
                    // The dock is laid out during the fade, but its icons
                    // cannot take the remote before the poster gets it back.
                    .disabled(deskCovered || caseReleasing || (deskReturnTarget != nil && !pendingBrowseRestore))
                    #endif
                    .transition(.opacity)
            }
            if let heldItem, !loadingCovers {
                Color.black.opacity(fichePresented && !heldItem.isSeriesCollection ? (livesBlur ? 0.36 : 0.68) : 0).ignoresSafeArea().allowsHitTesting(false)
                heldOverlay(heldItem, reader: reader)
                    // What stands above the fiche puts it out of focus too.
                    .blur(radius: livesBlur && (itemOptions != nil || library.alertMessage != nil) ? 16 : 0)
                    #if os(tvOS)
                    .disabled(caseReleasing || itemOptions != nil || library.alertMessage != nil)
                    #endif
            }
            #if os(tvOS)
            if edgesActive {
                // The bar of the home screen goes round; above and below it
                // there is nothing to reach.
                DeskEdgeStrips(edges: deskEdges, sides: edgeSides, focus: nativeFocus)
            }
            #endif
            if page == .player {
                playerPage
                    .background(Color.black)
                    .disabled(programmeGuide != nil)
                    .accessibilityHidden(programmeGuide != nil)
            }
            if let request = programmeGuide {
                programmeGuidePlayerOverlay(request)
                    #if os(tvOS)
                    .disabled(library.alertMessage != nil || loadingCovers)
                    #endif
            }
            if page == .player, let request = playerSettings {
                deskPlayerSettings(request)
                    #if os(tvOS)
                    .disabled(library.alertMessage != nil)
                    #endif
            }
            if zoneMode, !loadingCovers {
                Color.black.opacity(0.34).ignoresSafeArea().allowsHitTesting(false).transition(.opacity)
                zoneCaption
            }
            #if os(tvOS) && FLUX_CATALOG_UI_TESTING
            // Read the drawn selection independently from UIKit focus
            // without adding a focusable control to the fixture.
            FluxBrowseReader(selection: browse) {
                Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
                    .accessibilityElement().accessibilityLabel("Dock IPTV")
                    .accessibilityIdentifier("flux-catalog-logical-focus")
                    .accessibilityValue(focusID ?? "none")
            }
            #endif
            #if os(macOS)
            if windowHoldsKeys {
                Color.clear.frame(width: 1, height: 1)
                    .focusable().focused(nativeFocus, equals: Self.windowKeysID).focusEffectDisabled()
                    .allowsHitTesting(false).accessibilityHidden(true)
            }
            #endif
            if loadingCovers {
                loadingPanel
                    #if os(tvOS)
                    .disabled(library.alertMessage != nil)
                    #endif
            }
            if let item = itemOptions {
                deskItemPanel(item)
                    #if os(tvOS)
                    .disabled(library.alertMessage != nil)
                    #endif
            }
            if displayPanel {
                deskDisplayPanel
                    #if os(tvOS)
                    .disabled(library.alertMessage != nil)
                    #endif
            }
            if let message = library.alertMessage { deskNotice(message) }
            #if os(macOS)
            if let shelf = studioShelf {
                AppearanceStudio(shelf: shelf, kind: library.contentKind, start: fixtureStudioStart) { closeStudio() }
                    .transition(.opacity)
            }
            #endif
        }
        .coordinateSpace(name: "flux-desk-surface")
        .animation(stillMotion ? nil : .easeOut(duration: 0.2), value: playerSettings)
        #if os(macOS)
        .animation(stillMotion ? nil : .easeOut(duration: 0.22), value: studioShelf)
        #endif
        .animation(stillMotion ? nil : .easeOut(duration: 0.18), value: dockFan)
        .animation(stillMotion ? nil : .easeOut(duration: 0.16), value: zoneMode)
        .animation(stillMotion ? nil : .easeOut(duration: 0.14), value: zoneFocus)
        // From the first value: a part lit only at the first press would
        // rebuild the bar for that press.
        .onChange(of: focusChange, initial: true) { _, change in
            let id = change.id
            let part = deskZone(of: id)
            if litPart != part { litPart = part }
            #if os(tvOS)
            FluxPointerTargets.shared.focusedID = id
            #endif
            #if os(tvOS) && FLUX_CATALOG_UI_TESTING
            FluxPointerState.shared.benchFocus = id
            #endif
        }
        .onChange(of: page) { _, shown in
            zoneMode = false; dockFan = nil
        }
        #if os(tvOS)
        // The picture takes the thumb itself: no pointer over it, unless a
        // panel stands over it, the settings or the languages.
        .onChange(of: page == .player && !playerPanelOpen, initial: true) { _, picture in
            FluxPointerState.shared.suspended = picture
        }
        #endif
        .animation(stillMotion ? nil : .easeOut(duration: 0.2), value: loadingCovers)
        // The home screen shrinks toward the place its bar takes on the others.
        .animation(stillMotion ? nil : .spring(response: 0.46, dampingFraction: 0.88), value: showsHome)
        .animation(stillMotion ? nil : .easeOut(duration: 0.18), value: itemOptions?.id)
        .animation(stillMotion ? nil : .easeOut(duration: 0.18), value: displayPanel)
        .animation(stillMotion ? nil : .easeOut(duration: 0.18), value: library.alertMessage)
    }

    /// The home screen, or what waits of it under a title that one of its
    /// tiles opened. It is seen through the opening of that title, and under
    /// the fiche of a film, which covers it whole.
    private var deskHomeInPlace: some View {
        let shown = showsHome
        let seen = shown || homeOpens || asksOverSeries || (page == .catalogue && (heldItem?.isSeriesCollection == false || asksResume))
        return FluxStable(screens.home(shown: shown)) { deskHome }.equatable()
            .environment(\.fluxAway, !shown || guideOverScreen)
            // What the channels of the shelf broadcast, once the screen is at rest.
            .task(id: shown && !guideOverScreen ? homeGuideKey : "") {
                guard showsHome, !guideOverScreen, homeWantsGuide else { return }
                if library.isGuideOnDemand {
                    library.wantProgrammes(for: homeLiveGuideChannels)
                    await library.monitorGuide()
                } else {
                    do { try await Task.sleep(nanoseconds: 2_000_000_000) } catch { return }
                    await library.monitorGuide()
                }
            }
            .blur(radius: livesBlur && !shown && fichePresented ? 22 : 0)
            .allowsHitTesting(shown && !deskCovered)
            .leavesAccessibility(!shown)
            .accessibilityHidden(!shown || deskCovered)
            #if os(tvOS)
            .disabled(!shown || deskCovered)
            #else
            .disabled(!shown || loadingCovers || guideOverScreen)
            #endif
            .opacity(seen && !loadingCovers && !guideOverScreen ? 1 : 0)
            .transition(homeTransition)
            .deskBoxed()
    }

    /// The catalogue is the screen in front, perhaps under the fiche of a
    /// film. Without a source it welcomes, and the home screen does as well.
    private var showsCatalogue: Bool {
        !homeWaits && (page == .catalogue || page == .home && library.sources.isEmpty)
    }
    /// A video or the seasons of a series opened from the catalogue leave it
    /// where it is, to the exact place of its list. The guide that takes its
    /// place asks for the programmes of what it shows: it does not wait there.
    private var catalogueWaits: Bool {
        (page == .player || page == .series) && !showingLiveGuide && !library.sources.isEmpty && !homeWaits
    }
    private var deskCatalogueInPlace: some View {
        let shown = showsCatalogue
        return deskPlaced(FluxStable(screens.catalogue(shown: shown)) {
            if library.sources.isEmpty { firstSourceWelcome } else { catalogue }
        }.equatable(), shown: shown, seen: shown || asksOverSeries)
    }
    /// An episode is to play at once, and where it begins is asked first: the screen that it was
    /// asked from shows behind the question, and not the empty place of its fiche.
    private var asksOverSeries: Bool { page == .series && heldItem == nil && asksResume }

    @ViewBuilder private var deskPage: some View {
        if page == .settings { deskSettings }
        else if library.sources.isEmpty { firstSourceWelcome }
        else { seriesDetail }
    }

    /// A screen of the desk, beside its dock and under what opens over it. The guide takes its
    /// place: a screen read through it would only blur what it says.
    /// - Parameter seen: whether it shows behind a question, where it is not the screen in front.
    private func deskPlaced<Content: View>(_ content: Content, shown: Bool, seen: Bool? = nil) -> some View {
        content
            .environment(\.fluxAway, !shown || guideOverScreen)
            .padding(dockInsets)
            // The catalogue stays in place, out of focus, behind a fiche.
            .blur(radius: livesBlur && (fichePresented || itemOptions != nil || library.alertMessage != nil) ? 22 : 0)
            .allowsHitTesting(shown && !deskCovered)
            .leavesAccessibility(!shown)
            .accessibilityHidden(!shown || deskCovered)
            #if os(tvOS)
            // An open folder of the dock keeps the remote, as a panel does.
            .disabled(!shown || deskCovered || dockFan != nil)
            // When the system itself places the remote, because the
            // page under it went away (the seasons of a series), it
            // goes to the title that the remote returns to, and not
            // through the filter at the top of the column. Anywhere
            // else the system chooses as it always did.
            .defaultFocus(nativeFocus, deskReturnTarget)
            #else
            .disabled(!shown || deskCovered)
            #endif
            .opacity((seen ?? shown) && !loadingCovers && !guideOverScreen ? 1 : 0)
            .deskBoxed()
    }

    private var deskDock: some View {
        Group {
            if dockPosition == .bottom { deskBar } else {
                dockItself
                    .padding(dockEdge, FluxDockMetrics.edgeMargin)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: dockAlignment)
        .deskBoxed()
    }

    private var dockItself: some View {
        let plan = dockPlan()
        return dockItself(plan, fan: dockFanModel(plan))
    }

    private func dockItself(_ plan: DockPlan, fan: DockFan?, hero: CGFloat? = nil, crowded: Bool = false) -> some View {
        FluxDock(tiles: dockTiles(plan), breaks: plan.arrangement.breaks, shrink: plan.shrink,
                 selection: hero == nil ? dockSelection : [], focusedID: shownFocusID, showsFocus: focusShown,
                 accent: themeAccent, second: themeSecond, hero: hero, crowded: crowded,
                 interactive: hero != nil || (!deskCovered && !caseReleasing),
                 measurePlate: hero == nil && dockPosition.isVertical ? { size in
                     if size.width > 0, measuredSideDockWidth != size.width { measuredSideDockWidth = size.width }
                 } : nil,
                 hover: hero == nil ? nil : { homeHover = $0?.id; if let id = $0?.id { followHome(id) } },
                 zoneRing: hero == nil && zoneMode && deskZoneEntry(.dock) != nil ? zoneFocus == .dock : nil,
                 fan: fan, systemFocus: nativeFocus,
                 activate: { entry in pointerSelect(entry.id); dockActivate(entry) },
                 manage: { manageDock($0) }, remove: { removeDock($0) },
                 reorder: { shortcut, section, index in moveDock(shortcut, in: section, to: index) },
                 focusFanRow: { focusFan($0) }, closeFan: { closeDockFan() }, openFanRow: { openFanRow($0) }, manageFanRow: { manageFanRow($0) }, folderSymbol: { library.setDockSymbol($0, $1) }, openFanList: { openDockFanList() },
                 openSettings: { openSettings(.dock) }, space: hero == nil ? currentSpace : .home)
        .onChange(of: fan?.anchorID, initial: true) { _, visible in
            // A resize can move the open folder behind More or remove More.
            guard visible == nil, let anchor = dockFan, (hero != nil) == showsHome,
                  showsHome || dockVisible, dockFanModel(plan) == nil else { return }
            dockFan = nil
            let hidden = plan.arrangement.hidden.contains { $0.id == anchor }
            handDeskFocus(to: hidden ? DockEntry.moreID : currentDockID)
        }
    }

    /// Under an open folder the screen is dimmed and out of reach; a
    /// click beside the folder closes it.
    private var dockFanVeil: some View {
        Color.black.opacity(0.34).ignoresSafeArea()
            .contentShape(Rectangle()).onTapGesture { closeDockFan() }
            .transition(.opacity)
            .accessibilityHidden(true)
    }

    /// What the bar at the foot of the screen is drawn from.
    private struct BarKey: Equatable {
        let selection: Set<FluxDockItem>
        /// Selected with the keyboard; a television shows its own focus.
        let keyboard: String?
        /// The zones of the screen are shown, and whether the dock is the one chosen.
        let zone: Bool?
        let dock: DockPlan
        let fan: DockFan?
        let theme: VideoClubTheme
        let rich: Bool
        let interactive: Bool
        /// The screen in front, whose dock theme the bar takes.
        let space: FluxSpace
    }

    /// The two flanks have the same width: the dock stays in the middle.
    private var deskBar: some View {
        let plan = dockPlan()
        let fan = dockFanModel(plan)
        let key = BarKey(selection: dockSelection,
                         keyboard: focusShown ? shownFocusID : nil,
                         zone: zoneMode && deskZoneEntry(.dock) != nil ? zoneFocus == .dock : nil,
                         dock: plan, fan: fan, theme: theme, rich: richGlass,
                         interactive: !deskCovered && !caseReleasing, space: currentSpace)
        return FluxStable(key) { deskBarBody(plan, fan: fan) }.equatable()
    }
    private static let barFlank: CGFloat = 154

    private func deskBarBody(_ plan: DockPlan, fan: DockFan?) -> some View {
        FluxProbe.hit("bar")
        return dockItself(plan, fan: fan)
            #if os(tvOS)
            .focusSection()
            #endif
            .frame(maxWidth: .infinity)
            .padding(.bottom, FluxDockMetrics.edgeMargin)
    }

    /// Every catalogue has a search and a navigation column. Drawing their outline
    /// does not require resolving the focus target or enumerating its categories.
    private var catalogueZoneMap: some View {
        let parts: [DeskZone] = [.top, .column] + (visibleSlice.items.isEmpty ? [] : [.content]) + (deskReservesDock ? [.dock] : [])
        let model = DeskMapModel(parts: parts, active: zoneMode ? zoneFocus : focusShown ? litPart : nil, dock: dockPosition)
        return DeskMiniMap(model: model, canChangeZone: true).equatable().allowsHitTesting(false)
    }

    /// The parts of the settings: their column, their page, and the bar.
    private var settingsZoneMap: some View {
        let model = DeskMapModel(parts: deskReservesDock ? [.column, .content, .dock] : [.column, .content],
                                 active: deskZone(of: focusID) ?? .content, dock: dockPosition)
        return DeskMiniMap(model: model, canChangeZone: false).equatable().allowsHitTesting(false)
    }

    /// Back held down: the home screen at once, from wherever one is. The
    /// key of a keyboard, and the Back of the bar under a pointer or under
    /// the OK of a remote. The Menu button of an Apple TV held down belongs
    /// to the system, which shows its own home screen.
    func holdBack() {
        guard !library.sources.isEmpty, page != .home || heldItem != nil else { return }
        if library.alertMessage != nil { library.alertMessage = nil }
        itemOptions = nil; displayPanel = false; personalItem = nil; zoneMode = false; dockFan = nil
        showHome()
    }

    /// The studio covers the window; the keyboard comes back where it was.
    private func openStudio(_ shelf: StudioShelf) {
        #if os(macOS)
        studioReturnFocus = systemFocus
        studioShelf = shelf
        #endif
    }
    #if os(macOS)
    private func closeStudio() {
        let previous = studioReturnFocus
        studioShelf = nil
        Task { @MainActor in await Task.yield(); systemFocus = previous }
    }
    #endif

    /// What asks the settings to take the remote on their page; a television only.
    private var settingsPagesValue: Int {
        #if os(tvOS)
        settingsPagesRequest
        #else
        0
        #endif
    }

    private var deskSettings: some View {
        PlaybackSettingsView(playback: playback, inline: true, initialPage: settingsRequest.page,
                             initialSourceEditor: settingsRequest.sourceEditor, initialFolderID: settingsRequest.folderID, remoteVisible: $showRemote,
                             expandsBesideDock: sideDock,
                             backTitle: deskBackTitle,
                             goBack: { back() }, goHome: { showHome() },
                             navigationFocus: focusShown ? shownFocusID : nil,
                             close: { leaveSettings(atOnce: true) }, sourceSaved: { home() }, openStudio: { openStudio($0) },
                             pagesRequest: settingsPagesValue, headingAccessory: AnyView(settingsZoneMap))
            .environmentObject(library)
            #if os(macOS)
            .environment(settingsKeys)
            #endif
            .id(settingsRequest.revision)
        .deskBoxed()
    }

    /// Favourites and lists of one title, above the dimmed screen.
    private func deskItemPanel(_ item: IPTVItem) -> some View {
        ZStack {
            Color.black.opacity(0.45).ignoresSafeArea()
                .contentShape(Rectangle()).onTapGesture { itemOptions = nil }
            itemPanel(item)
                .fluxWindow(radius: Desk.pt(28))
                .background { Color.clear.contentShape(Rectangle()).onTapGesture {} }
                .accessibilityAction(.escape) { itemOptions = nil }
                .shadow(color: .black.opacity(0.45), radius: Desk.pt(30), y: 16)
                // Like a fiche, the panel never slides under the dock.
                .padding(dockInsets)
        }
        .transition(.opacity)
        .deskBoxed()
    }

    /// How the titles stand, at the side of the catalogue that changes as it
    /// is chosen: nothing is dimmed nor put out of focus.
    private var deskDisplayPanel: some View {
        ZStack(alignment: .trailing) {
            Color.clear.ignoresSafeArea().contentShape(Rectangle()).onTapGesture { displayPanel = false }
            CatalogDisplayPanel(axis: shownAxis, ordered: library.followsChosenOrder, gathers: library.contentKind != .live) { displayPanel = false }
                .background { Color.clear.contentShape(Rectangle()).onTapGesture {} }
                .accessibilityAction(.escape) { displayPanel = false }
                .shadow(color: .black.opacity(0.5), radius: Desk.pt(30), y: 10)
                .padding(dockInsets)
        }
        .transition(.opacity)
        .accessibilityAddTraits(.isModal)
        .deskBoxed()
    }

    /// A message of the library, shown in the window rather than as an alert.
    private func deskNotice(_ message: String) -> some View {
        ZStack {
            Color.black.opacity(0.45).ignoresSafeArea().contentShape(Rectangle())
            VStack(alignment: .leading, spacing: Desk.pt(16)) {
                Label("Dock IPTV", systemImage: "exclamationmark.bubble.fill")
                    .font(Desk.font(.headline)).foregroundStyle(themeAccent)
                Text(message).font(Desk.font(.title3)).fixedSize(horizontal: false, vertical: true)
                HStack {
                    Spacer()
                    Button { library.alertMessage = nil } label: {
                        Text("OK").font(Desk.font(.headline)).padding(.horizontal, Desk.pt(28)).padding(.vertical, Desk.pt(10))
                            .fluxThemedNavigation(selected: true, tint: themeAccent, radius: Desk.pt(15))
                            #if os(tvOS)
                            .background(DeskFocusReport { FluxFocusLedger.shared.report("desk-notice-ok", focused: $0) })
                            #endif
                    }.buttonStyle(FluxBareButtonStyle())
                    #if os(tvOS)
                    // What a message covers is only put out of reach: the
                    // focus stays there until the message asks for it.
                    .focused($noticeFocus)
                    .fluxPointerTarget("desk-notice-ok", $noticeFocus)
                    .task(id: message) {
                        for _ in 0..<15 {
                            guard !Task.isCancelled, library.alertMessage == message,
                                  FluxFocusLedger.shared.real != "desk-notice-ok" else { return }
                            if noticeFocus { noticeFocus = false }
                            await Task.yield()
                            guard !Task.isCancelled, library.alertMessage == message,
                                  FluxFocusLedger.shared.real != "desk-notice-ok" else { return }
                            noticeFocus = true
                            do { try await Task.sleep(for: .milliseconds(100)) } catch { return }
                        }
                    }
                    #endif
                    .accessibilityIdentifier("desk-notice-ok")
                }
            }
            .padding(Desk.pt(24)).frame(maxWidth: Desk.pt(540)).fluxWindow(radius: Desk.pt(26))
            .shadow(color: .black.opacity(0.45), radius: Desk.pt(30), y: 16)
        }
        .transition(.opacity)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
        .deskBoxed()
    }

    #if os(macOS)
    func deskDismissWithKey(_ key: KeyEquivalent) -> Bool {
        if library.alertMessage != nil {
            // Nothing under the message moves until it is acknowledged.
            if key == .return || key == .escape || key == .space { library.alertMessage = nil }
            return true
        }
        if itemOptions != nil, key == .escape { itemOptions = nil; return true }
        if displayPanel, key == .escape { displayPanel = false; return true }
        if playerTracks, key == .escape { closePlayerTracks(); return true }
        if playerSettings != nil, key == .escape { closePlayerSettings(); return true }
        return false
    }
    #endif

    /// Settings of the player, asked for during playback: the same glass
    /// panels as the settings screen, above the picture that keeps playing.
    private func deskPlayerSettings(_ request: DeskSettingsRequest) -> some View {
        ZStack {
            Color.black.opacity(0.30).ignoresSafeArea()
                .contentShape(Rectangle()).onTapGesture { closePlayerSettings() }
            PlaybackSettingsView(playback: playback, inline: true, overPlayback: true, initialPage: request.page,
                                 close: { closePlayerSettings() })
                .environmentObject(library)
                .id(request.revision)
                .frame(maxWidth: Desk.pt(1180), maxHeight: Desk.pt(780))
                .padding(.vertical, Desk.pt(44))
        }
        .transition(.opacity)
        .accessibilityAddTraits(.isModal)
        .deskBoxed()
    }

    // MARK: What the dock keeps

    /// What the dock holds, fitted to the room it has: cheap to build and to
    /// compare at every update of the screen. The pictures of its titles
    /// are looked up only when it changes.
    struct DockPlan: Equatable {
        var arrangement = DockArrangement(groups: [])
        var shrink: CGFloat = 1
        // Compare shared storage before walking any folder or list.
        var sections: [DockSection] = []
        var lists: [FavoritePreset] = []
        var orders: [[String]?] = []
        var sourceID: UUID?
        var personalRevision: UUID?
        /// What was watched of the video in progress, in fiftieths.
        var progress: Int?
        /// The catalogue that the titles are looked up in.
        var catalogue: UUID?
        var ready = false
        var ids: [String] { arrangement.entries.map(\.id) }
    }

    /// Room that the bar has along its edge.
    private func dockLength(_ position: FluxDockPosition) -> CGFloat {
        // Before the window is measured nothing is known to be too long.
        guard deskWidth > 0, browserHeight > 0 else { return .greatestFiniteMagnitude }
        switch position {
        // Between Back and the plan of the screen, which keep the same width on each side.
        case .bottom: return max(0, deskWidth - 2 * (Desk.pt(Self.barFlank) + FluxDockMetrics(position).growth))
        case .top: return max(0, deskWidth - Desk.pt(48) - 2 * FluxDockMetrics(position).growth)
        case .leading, .trailing: return max(0, browserHeight - 2 * (Desk.pt(75) + FluxDockMetrics(position).growth))
        }
    }

    /// The film or the episode watched last that was left unfinished. The
    /// recents know the series of an episode; a film that was watched
    /// before the dock kept recents is found in the catalogue.
    private func dockResume(_ shelf: DockShelf) -> DockShortcut? {
        let source = library.selectedSourceID
        // The twelve latest, in one reading of the history: it keeps up to
        // 1,000 titles, and sorting them all took 0.12 to 0.47 ms on a Mac
        // at each move of the remote; kept in one reading, 11 to 21 µs,
        // compiled as a whole module (bench of the 0.9.10).
        // Those of this source only: twelve films of another one hid them.
        for id in screens.unfinished(playback, source: source) {
            if let recent = shelf.recent(played: id, sourceID: source) { return recent }
            if let item = library.catalogItem(id: id), item.kind == .movie, item.sourceID == source { return DockShortcut(item: item) }
        }
        return nil
    }

    /// `hero`: the bar of the home screen, which is laid out as a bar at
    /// the bottom whatever edge the other screens give it.
    func dockPlan(hero: Bool = false) -> DockPlan {
        let layout = dockLayout(hero: hero)
        guard !layout.compact else { return DockPlan(arrangement: layout.arrangement) }
        let shelf = library.visibleDockShelf, arrangement = layout.arrangement, room = layout.room, resume = layout.resume
        var lists: [FavoritePreset] = []
        var orders: [[String]?] = []
        var hasFolder = false
        for entry in arrangement.entries {
            switch entry {
            case .stack(let id):
                guard let list = library.displayList(id: id) else { continue }
                lists.append(list)
                orders.append(library.listOrder(id))
            case .folder: hasFolder = true
            default: break
            }
        }
        let progress = resume?.playedID.flatMap { playback.history.entries[$0] }.map { Int(($0.fraction * 50).rounded()) }
        return DockPlan(arrangement: arrangement,
                        shrink: hero ? 1 : FluxDockMetrics.shrink(layout.position, count: arrangement.entries.count, breaks: arrangement.breaks.count, room: room),
                        sections: hasFolder ? shelf.sections : [], lists: lists, orders: orders,
                        sourceID: library.selectedSourceID, personalRevision: library.personalRevision,
                        progress: progress, catalogue: library.browsingRevision, ready: library.browsingCatalogReady)
    }

    /// What the remote walks along the bar: its icons, in order. A move
    /// needs nothing else of the plan, whose signs of what the folders hold
    /// read each list whole.
    func dockEntryIDs(hero: Bool = false) -> [String] { dockLayout(hero: hero).arrangement.entries.map(\.id) }

    /// What the bar holds, fitted to the room of its edge.
    private struct DockLayout {
        var arrangement: DockArrangement
        var position: FluxDockPosition = .bottom
        var room: CGFloat = 0
        var resume: DockShortcut? = nil
        /// The compact bar under the column, which holds its destinations.
        var compact = false
    }

    private func dockLayout(hero: Bool) -> DockLayout {
        let destinations = FluxDockItem.order(from: dockOrder)
        let position: FluxDockPosition = hero ? .bottom : dockPosition
        // Without a source the bar has nothing to stack: its destinations,
        // as they are.
        guard !library.sources.isEmpty else {
            return DockLayout(arrangement: DockArrangement(groups: [destinations.map(DockEntry.destination)]), compact: true)
        }
        let shelf = library.displayDockShelf
        let resume = dockShowsResume ? dockResume(shelf) : nil
        var arrangement = shelf.arrangement(destinations: destinations, sourceID: library.selectedSourceID,
                                            lists: library.allDisplayLists.map(\.id), recentCount: dockRecentCount, resume: resume)
        let room = dockLength(position)
        if hero {
            // One bar, as under the other screens, at the size of the home
            // screen: what it cannot hold goes into the folder of the
            // others, the shortcuts first, then the recents.
            let limit = max(heroLimit(of: arrangement.entries.count), destinations.count + 1)
            if arrangement.entries.count > limit {
                let spared = arrangement.fitted(to: limit, sparingRecents: true)
                arrangement = spared.entries.count > limit ? arrangement.fitted(to: limit) : spared
            }
        } else {
            let capacity = min(position.isVertical ? 9 : 12, FluxDockMetrics.capacity(position, room: room, breaks: arrangement.breaks.count))
            if arrangement.entries.count > capacity { arrangement = arrangement.fitted(to: max(capacity, destinations.count + 1)) }
        }
        return DockLayout(arrangement: arrangement, position: position, room: room, resume: resume)
    }

    /// How many of `total` icons the bar of the home screen holds: twelve,
    /// at close to nine tenths of their size. Once more titles watched last
    /// were asked for than the first three, the icons shrink to two thirds
    /// before any of them goes into « Autres » : the number chosen is the
    /// number seen.
    private func heroLimit(of total: Int) -> Int {
        let width = deskWidth > 0 ? deskWidth : 1920 * Desk.scale
        let usual = min(12, FluxDockMetrics.heroRowCapacity(width: width))
        guard dockRecentCount > DockShelf.recentCountDefault else { return usual }
        return max(usual, min(total, FluxDockMetrics.heroRowCapacity(width: width, scale: 0.66)))
    }
    /// The bar of the home screen: one row, whose surplus is in Autres.
    func heroRows(_ plan: DockPlan) -> [DockArrangement] { [plan.arrangement] }

    /// The first titles of a list, in the order of their names: a list
    /// keeps them in none. Only those shown are ordered (`sortedPrefix`):
    /// the covers of a list are asked at each move along the bar.
    private func dockListItems(_ listID: String, limit: Int) -> [IPTVItem] {
        guard let list = library.displayList(id: listID) else { return [] }
        return screens.preview(list, in: library, limit: limit)
    }

    private func dockItem(_ shortcut: DockShortcut) -> IPTVItem? {
        shortcut.sourceID == library.selectedSourceID ? library.catalogItem(id: shortcut.itemID) : nil
    }

    /// The icons of the bar, with the pictures of their titles.
    private func dockTiles(_ plan: DockPlan) -> [DockTile] {
        plan.arrangement.entries.map { entry in
            switch entry {
            case .destination(let item):
                return DockTile(entry: entry, name: item.title, full: item.title, face: .destination(item))
            // Under an icon a name is cut short: the label of its language,
            // the same on every title of a catalogue, would be all that is
            // left of it. The whole name stands above the icon pointed at.
            case .shortcut(let shortcut, _), .recent(let shortcut):
                return DockTile(entry: entry, name: MediaLanguage.bareTitle(of: shortcut.name), full: shortcut.title,
                                face: .title(dockItem(shortcut), kind: shortcut.kind, badge: shortcut.badge, progress: nil))
            case .resume(let shortcut):
                return DockTile(entry: entry, name: MediaLanguage.bareTitle(of: shortcut.name), full: "Reprendre « \(shortcut.title) »",
                                face: .title(dockItem(shortcut), kind: shortcut.kind, badge: shortcut.badge,
                                             progress: Double(plan.progress ?? 0) / 50))
            case .stack(let listID):
                let list = library.displayList(id: listID)
                let count = list?.itemIDs.count ?? 0
                let name = list?.name ?? "Liste"
                return DockTile(entry: entry, name: name,
                                full: "\(name) · \(list?.kind.frenchTitle ?? "Favoris") · \(count) \(count == 1 ? "titre" : "titres")",
                                face: .folder(covers: dockListItems(listID, limit: 3), count: count, symbol: AutoShelf(listID: listID)?.symbol ?? "star.fill"))
            case .folder(let sectionID):
                let shelf = library.visibleDockShelf
                let folder = shelf.section(id: sectionID)
                let titles = shelf.titles(under: sectionID, sourceID: library.selectedSourceID)
                let inside = shelf.descendants(of: sectionID).count
                let name = folder?.name ?? "Dossier"
                // The icon chosen for it, or the pictures of its first titles.
                return DockTile(entry: entry, name: name,
                                full: "\(name) · \(titles.count) \(titles.count == 1 ? "titre" : "titres")"
                                    + (inside > 0 ? " · \(inside) \(inside == 1 ? "dossier" : "dossiers")" : ""),
                                face: .folder(covers: folder?.symbol == nil ? Array(titles.lazy.compactMap { dockItem($0) }.prefix(3)) : [],
                                              count: titles.count, symbol: folder?.symbol ?? "folder.fill"))
            case .more:
                let hidden = plan.arrangement.hidden.compactMap(\.shortcut)
                return DockTile(entry: entry, name: "Autres", full: "Autres raccourcis",
                                face: .folder(covers: Array(hidden.lazy.compactMap { dockItem($0) }.prefix(3)), count: plan.arrangement.hidden.count,
                                              symbol: "ellipsis"))
            }
        }
    }

    /// Titles that an open folder has the height to show above the bar.
    private var dockFanRoom: Int {
        let metrics = FluxDockMetrics(.bottom)
        let row = metrics.fanSide + metrics.fanGap
        return max(3, min(8, Int((browserHeight - FluxDockMetrics.thickness(.bottom) - Desk.pt(120)) / row) - 1))
    }

    /// The same above the bar of the home screen, whose titles are as large
    /// as its icons: from the plate up to the name of the application and
    /// the time, which a folder must not reach.
    private func homeFanRoom(_ plan: DockPlan) -> Int {
        let size = homeSize.height > 0 ? homeSize : CGSize(width: deskWidth > 0 ? deskWidth : 1920 * Desk.scale, height: browserHeight)
        let layout = homeLayout(plan, size: size)
        let metrics = layout.metrics
        // The fan stands a little into the plate, as above any bar.
        let bottom = layout.plateTop + metrics.platePadding - metrics.fanClearance - metrics.cell.height * CGFloat(dockZoom.maximumScale(base: metrics.maximumScale) - 1)
        let top = Self.homeBarHeight + Desk.pt(16)
        let side = metrics.fanSide, gap = metrics.fanGap
        let slots = Int((bottom - top + gap) / (side + gap))
        return max(2, min(8, slots - 1))
    }

    /// The folder that is open above the bar, with its titles.
    func dockFanModel(_ plan: DockPlan) -> DockFan? {
        guard let id = dockFan, let anchor = plan.arrangement.entry(id: id) else { return nil }
        let entry = anchor == .more ? overflowChild ?? anchor : anchor
        let fanRoom = showsHome ? homeFanRoom(plan) : dockFanRoom
        switch entry {
        case .stack(let listID):
            guard let list = library.displayList(id: listID) else { return nil }
            let rows = dockListItems(listID, limit: fanRoom).map { DockFanRow(shortcut: DockShortcut(item: $0), item: $0) }
            return DockFan(anchorID: id, title: list.name, rows: rows, more: max(0, list.itemIDs.count - rows.count), listTitle: nil)
        case .folder(let top):
            let shelf = library.visibleDockShelf, source = library.selectedSourceID
            // The folder of the bar, or one that was opened inside it.
            let inner = dockFanFolder.flatMap { id in shelf.path(to: id).contains { $0.id == top } ? shelf.section(id: id) : nil }
            guard let shown = inner ?? shelf.section(id: top) else { return nil }
            let content = shelf.content(of: shown.id, sourceID: source)
            let count = content.folders.count + content.shortcuts.count
            // Inside another folder, the first row leads back; the titles
            // the fan has no room for open on their detail among the
            // favourites (David, 6/12: no more « Gérer le dossier »).
            let paged = shown.id != top || count > fanRoom
            let room = max(2, fanRoom - (paged ? 1 : 0))
            let page = min(dockFanPage, max(0, (count - 1) / room))
            let start = page * room, end = min(start + room, count)
            let rest = count - end
            var rows: [DockFanRow] = []
            if page > 0 { rows.append(DockFanRow(up: "Précédents")) }
            else if shown.id != top { rows.append(DockFanRow(up: shown.parentID.flatMap { shelf.section(id: $0)?.name } ?? "Retour")) }
            // Resolve covers and nested counts for the visible rows only.
            for index in start..<end {
                if index < content.folders.count {
                    let folder = content.folders[index]
                    let titles = shelf.titles(under: folder.id, sourceID: source)
                    rows.append(DockFanRow(folder: folder.id, name: folder.name, count: titles.count, symbol: folder.symbol,
                                           covers: folder.symbol == nil ? titles.prefix(1).compactMap { dockItem($0) } : []))
                } else {
                    let shortcut = content.shortcuts[index - content.folders.count]
                    rows.append(DockFanRow(shortcut: shortcut, item: dockItem(shortcut)))
                }
            }
            return DockFan(anchorID: id, title: shelf.path(to: shown.id).map(\.name).joined(separator: " › "), rows: rows, more: rest,
                           listTitle: rest > 0 ? InterfaceLanguage.format("Tout afficher · %lld de plus", rest) : InterfaceLanguage.text("Voir dans Favoris"),
                           lastSymbol: "star.square.fill")
        case .more:
            let hidden = plan.arrangement.hidden
            let room = max(1, fanRoom - 1)
            let page = min(dockFanPage, max(0, (hidden.count - 1) / room))
            var rows: [DockFanRow] = page > 0 ? [DockFanRow(up: "Précédents")] : []
            let start = page * room
            for entry in hidden.dropFirst(start).prefix(room) {
                var row: DockFanRow
                switch entry {
                case .folder(let folderID):
                    guard let folder = library.visibleDockShelf.section(id: folderID) else { continue }
                    let titles = library.visibleDockShelf.titles(under: folderID, sourceID: library.selectedSourceID)
                    row = DockFanRow(folder: folderID, name: folder.name, count: titles.count, symbol: folder.symbol,
                                     covers: titles.prefix(1).compactMap { dockItem($0) })
                case .stack(let listID):
                    guard let list = library.displayList(id: listID) else { continue }
                    row = DockFanRow(folder: listID, name: list.name, count: list.itemIDs.count,
                                     symbol: AutoShelf(listID: listID)?.symbol ?? "star.fill", covers: [])
                default:
                    guard let shortcut = entry.shortcut else { continue }
                    row = DockFanRow(shortcut: shortcut, item: dockItem(shortcut))
                }
                row.overflowEntry = entry
                rows.append(row)
            }
            let rest = max(0, hidden.count - start - room)
            let opensFavorites = rest == 0 && hidden.contains { entry in
                if case .shortcut = entry { true } else if case .folder = entry { true } else { false }
            }
            return DockFan(anchorID: id, title: "Autres raccourcis", rows: rows, more: rest,
                           listTitle: rest > 0 ? "Suite · \(rest) de plus" : opensFavorites ? "Voir dans Favoris" : "Raccourcis et dossiers",
                           lastSymbol: rest > 0 ? "chevron.up.circle.fill" : opensFavorites ? "star.square.fill" : "slider.horizontal.3")
        case .destination, .shortcut, .resume, .recent: return nil
        }
    }

    /// OK on a row of the open folder: a title opens, a folder shows what
    /// it holds in the place of this one, and the first row leads back.
    private func manageFanRow(_ row: DockFanRow) {
        guard let physical = dockFan else { return }
        if let entry = row.overflowEntry { manageDock(entry, returningTo: physical); return }
        guard let shortcut = row.shortcut else { return }
        let anchor = physical == DockEntry.moreID ? overflowChild?.id ?? physical : physical
        if anchor.hasPrefix(DockEntry.folderPrefix) {
            let section = dockFanFolder ?? String(anchor.dropFirst(DockEntry.folderPrefix.count))
            manageDock(.shortcut(shortcut, section: section), returningTo: physical)
        } else if anchor == DockEntry.moreID,
                  let entry = dockPlan(hero: showsHome).arrangement.hidden.first(where: { $0.shortcut?.id == shortcut.id }) {
            manageDock(entry, returningTo: physical)
        } else if let item = dockItem(shortcut) {
            closeDockFan()
            chooseFavorites(item)
        }
    }

    func openFanRow(_ row: DockFanRow) {
        guard itemOptions == nil, dockFan != nil else { return }
        if let entry = row.overflowEntry {
            if entry.isFolder {
                overflowChild = entry
                overflowPage = dockFanPage
                dockFanFolder = nil
                dockFanPage = 0
                focusFan(nil)
            } else { dockActivate(entry) }
            return
        }
        switch row.kind {
        case .title(let shortcut, _): openShortcut(shortcut, resuming: false)
        case .folder(let id, _, _, _, _):
            dockFanFolder = id; dockFanPage = 0
            focusFan(nil)
        case .up: _ = stepFanBack()
        }
    }

    /// One step back in the open folder: to the titles before these, or to
    /// the folder that holds this one. False in the folder of the bar.
    @discardableResult func stepFanBack() -> Bool {
        guard let physical = dockFan else { return false }
        let anchor = physical == DockEntry.moreID ? overflowChild?.id ?? physical : physical
        if dockFanPage > 0 { dockFanPage -= 1; focusFan(nil); return true }
        guard let inner = dockFanFolder, let parent = library.visibleDockShelf.section(id: inner)?.parentID else {
            if physical == DockEntry.moreID, let child = overflowChild {
                overflowChild = nil
                dockFanPage = overflowPage
                focusFan(DockEntry.fanPrefix + child.id)
                return true
            }
            return false
        }
        dockFanFolder = DockEntry.folderPrefix + parent == anchor ? nil : parent
        // Back on the row of the folder that was left.
        focusFan(DockEntry.fanFolderPrefix + inner)
        return true
    }

    /// Gives the remote or the keyboard to a row of the fan as it now is:
    /// the one named, or the first title after the way back.
    private func focusFan(_ wanted: String?) {
        guard let anchor = dockFan, let fan = dockFanModel(dockPlan(hero: showsHome)) else { return }
        let first = fan.rows.first { $0.id != DockEntry.fanUpID }?.id ?? fan.ids.first
        guard let id = wanted.flatMap({ fan.ids.contains($0) ? $0 : nil }) ?? first else { return }
        focusID = id
        #if os(tvOS)
        // Its rows come with this update: the one wanted takes the remote after it.
        holdRemote(on: id) { dockFan == anchor && focusID == id }
        #else
        requestFanFocus(id, anchor: anchor)
        #endif
    }

    #if os(macOS)
    private func requestFanFocus(_ id: String, anchor: String) {
        if remoteNavigationActive, !voiceOverEnabled {
            pendingFanRow = systemFocus == id ? nil : id
        } else {
            // A click can open the fan without showing the keyboard selection.
            Task { @MainActor in
                await Task.yield()
                if dockFan == anchor, focusID == id { systemFocus = id }
            }
        }
    }
    #endif

    /// A press on an icon of the dock.
    func dockActivate(_ entry: DockEntry) {
        // The release that ends a long press has opened the lists of the title.
        guard itemOptions == nil else { return }
        switch entry {
        case .destination(let item): dockAction(item)
        case .shortcut(let shortcut, _), .recent(let shortcut): openShortcut(shortcut, resuming: false)
        case .resume(let shortcut): openShortcut(shortcut, resuming: true)
        case .stack, .folder, .more: toggleDockFan(entry.id)
        }
    }

    /// Shows the catalogue of a kind, out of the favourites.
    private func enterSection(_ kind: IPTVMediaKind) {
        homeReturn = nil
        let leavingFavorites = favoritesMode
        newListKind = nil; renamingList = false; confirmingListDeletion = false
        favoritesMode = false; sidebarCountries = false
        searchFocus = false; liveGroupSearchFocus = false
        library.leaveSearchScreen()
        if library.contentKind == kind { home() } else { changeKind(kind) }
        if leavingFavorites { library.selectedPresetID = nil; library.favoriteDockSectionID = nil }
    }

    private func cancelShortcut() {
        guard let task = shortcutTask else { return }
        task.cancel()
        shortcutTask = nil
        homeReturn = nil
    }

    /// Opens what a shortcut stands for: a channel plays, a film shows its
    /// fiche, a series its seasons, a season or an episode the fiche of the
    /// series on it. The video in progress plays on from where it stopped,
    /// or from where `fromBeginning` says, when that was asked already.
    /// - Parameter known: the title itself, where the screen shows it: its
    ///   identifier may have been another title's in an older list, which a
    ///   shortcut of that time still means.
    /// - Parameter tile: the tile of the home screen that stands for it, which
    ///   waits there for Back.
    func openShortcut(_ shortcut: DockShortcut, resuming: Bool, fromBeginning: Bool? = nil, title known: IPTVItem? = nil,
                      from tile: HomeTileFocus? = nil) {
        dockFan = nil
        guard let item = known.flatMap({ library.mayOpen($0) ? $0 : nil }) ?? dockItem(shortcut) else {
            library.alertMessage = library.isLoading || !library.browsingCatalogReady
                ? "Le catalogue se charge : « \(shortcut.title) » pourra s’ouvrir dans un instant."
                : "« \(shortcut.title) » n’est plus dans le catalogue de cette source."
            return
        }
        catalogDockReturnID = nil
        let moved = library.contentKind != shortcut.kind
        enterSection(shortcut.kind)
        homeReturn = tile
        let open = {
            // The section must not take the remote back for what it remembers.
            cancelBrowsingRestore()
            switch shortcut.target {
            case .channel: series = nil; seasons = []; playItem(item)
            case .film:
                if resuming {
                    series = nil; seasons = []
                    if let fromBeginning { beginPlayback(item, fromBeginning: fromBeginning) } else { playItem(item) }
                } else { library.selectedItemID = item.id; setPreview(item); showCase(item) }
            case .series: loadSeries(item, play: resuming)
            case .season: loadSeries(item, season: shortcut.season, play: resuming)
            case .episode: loadSeries(item, season: shortcut.season, episodeID: shortcut.episodeID, play: resuming)
            }
            recordPlace()
        }
        // Another section shows its own catalogue first, in this update.
        guard moved else { open(); return }
        let session = library.personalSession, token = caseToken
        shortcutTask = Task { @MainActor in
            await Task.yield()
            guard !Task.isCancelled else { return }
            shortcutTask = nil
            guard caseToken == token, page == .catalogue, heldItem == nil, !favoritesMode,
                  !library.searchScreen, library.contentKind == shortcut.kind, library.personalSession == session,
                  library.selectedSourceID == item.sourceID, library.mayOpen(item) else {
                homeReturn = nil
                return
            }
            open()
        }
    }

    private func toggleDockFan(_ id: String) {
        if dockFan == id { closeDockFan(); return }
        dockFan = id
        overflowChild = nil; overflowPage = 0
        dockFanFolder = nil; dockFanPage = 0
        guard let first = dockFanModel(dockPlan(hero: showsHome))?.ids.first else {
            dockFan = nil
            handDeskFocus(to: currentDockID)
            return
        }
        focusID = first
        #if os(tvOS)
        // Its titles come with this update: the first takes the remote after it.
        holdRemote(on: first) { dockFan == id }
        #else
        requestFanFocus(first, anchor: id)
        #endif
    }

    /// Closes the open folder; the remote goes back to its icon.
    func closeDockFan() {
        guard let id = dockFan else { return }
        dockFan = nil
        guard let current = focusID, current.hasPrefix(DockEntry.fanPrefix) else { return }
        focusID = id
        #if os(tvOS)
        holdRemote(on: id) { dockFan == nil && focusID == id }
        #else
        systemFocus = id
        #endif
    }

    /// Last row of an open folder: the list on its own screen, or every
    /// shortcut of the dock in the settings.
    private func openDockFanList() {
        guard let physical = dockFan else { return }
        let id = physical == DockEntry.moreID ? overflowChild?.id ?? physical : physical
        if id.hasPrefix(DockEntry.folderPrefix) {
            // The folder opens among the favourites, on the detail of all
            // that it keeps at any depth, never in the settings (David, 6/12).
            let folderID = dockFanFolder ?? String(id.dropFirst(DockEntry.folderPrefix.count))
            dockFan = nil
            guard let folder = library.visibleDockShelf.section(id: folderID) else { return }
            let kept = library.visibleDockShelf.titles(under: folderID, sourceID: library.selectedSourceID)
            enterFavorites()
            selectFavoriteShelf(folder, kind: kept.first?.kind ?? library.contentKind)
            #if os(tvOS)
            restoreBrowsingContext()
            #endif
            return
        }
        if id == DockEntry.moreID {
            if let fan = dockFanModel(dockPlan(hero: showsHome)), fan.more > 0 { dockFanPage += 1; focusFan(nil); return }
            // The shortcuts the bar has no room for: Favoris, on the section
            // of the dock that keeps the first of them, as a folder opens on
            // its titles. A folder the bar hides opens on its detail too.
            // The settings of the dock when it hides neither.
            let hidden = dockPlan(hero: showsHome).arrangement.hidden
            let kept = hidden.lazy.compactMap { entry -> (shortcut: DockShortcut, section: String)? in
                if case .shortcut(let shortcut, let section) = entry { return (shortcut, section) }
                return nil
            }.first
            dockFan = nil
            guard let kept, let section = library.visibleDockShelf.tree.first(where: { $0.section.id == kept.section })?.section else {
                let folderID = hidden.lazy.compactMap { entry -> String? in
                    if case .folder(let id) = entry { return id }
                    return nil
                }.first
                guard let folderID, let folder = library.visibleDockShelf.section(id: folderID) else {
                    openSettings(.dock, folderID: nil); return
                }
                let keptTitles = library.visibleDockShelf.titles(under: folderID, sourceID: library.selectedSourceID)
                enterFavorites()
                selectFavoriteShelf(folder, kind: keptTitles.first?.kind ?? library.contentKind)
                #if os(tvOS)
                restoreBrowsingContext()
                #endif
                return
            }
            enterFavorites()
            selectFavoriteShelf(section, kind: kept.shortcut.kind)
            #if os(tvOS)
            restoreBrowsingContext()
            #endif
            return
        }
        dockFan = nil
        guard id.hasPrefix(DockEntry.stackPrefix),
              let list = library.displayList(id: String(id.dropFirst(DockEntry.stackPrefix.count))) else { return }
        enterFavorites()
        selectFavoriteList(list)
        #if os(tvOS)
        restoreBrowsingContext()
        #endif
    }

    /// The lists of the title that an icon stands for, where it can leave
    /// the dock or join a section of it.
    private func manageDock(_ entry: DockEntry, returningTo anchor: String? = nil) {
        if case .folder(let id) = entry {
            dockFan = nil
            openSettings(.dock, folderID: id)
            return
        }
        // A list leaves the bar there, and a library that fills itself is
        // chosen there too.
        if case .stack = entry {
            dockFan = nil
            openSettings(.dock)
            return
        }
        guard let shortcut = entry.shortcut else { return }
        dockFan = nil
        // What the catalogue no longer holds can only leave the bar.
        guard let item = dockItem(shortcut) else {
            removeDock(entry)
            if let anchor {
                let icons = dockEntryIDs(hero: showsHome)
                handDeskFocus(to: icons.contains(anchor) ? anchor : currentDockID)
            }
            return
        }
        // A folder inside More has no button of its own.
        focusID = anchor ?? entry.id
        itemDockExtra = shortcut.target == .season || shortcut.target == .episode ? shortcut : nil
        itemOptions = item
    }

    private func removeDock(_ entry: DockEntry) {
        switch entry {
        case .shortcut(let shortcut, let section):
            // From this section only: another one may keep it.
            library.removeDockShortcut(shortcut.id, from: section)
        case .recent(let shortcut): library.forgetDockRecent(shortcut.id)
        case .stack(let listID): library.setDockStack(listID, shown: false)
        case .destination, .resume, .folder, .more: break
        }
        if focusID == entry.id { focusID = currentDockID }
    }

    /// A shortcut dragged among those of its section that this source shows.
    private func moveDock(_ shortcut: DockShortcut, in section: String, to index: Int) {
        guard let all = library.visibleDockShelf.section(id: section)?.shortcuts else { return }
        let shown = all.filter { $0.sourceID == library.selectedSourceID }
        guard shown.indices.contains(index), let target = all.firstIndex(where: { $0.id == shown[index].id }) else { return }
        library.moveDockShortcut(shortcut.id, in: section, to: target)
    }

    // MARK: Destinations

    /// `returning`: Back shows this screen again, where it was left; opened
    /// from the bar, the films and the series stand on their first title.
    private func dockAction(_ item: FluxDockItem, returning: Bool = false) {
        dockFan = nil
        // A section is chosen: the cover that a held press left for the bar
        // is no longer where the opposite arrow leads.
        catalogDockReturnID = nil
        switch item {
        case .live, .movie, .series:
            if let kind = item.mediaKind { showSection(kind, fromTheTop: !returning) }
        case .search:
            // From the home screen the search opens over the section used last
            // without adding that section to the navigation history.
            let fromHome = page == .home
            if fromHome { showSection(library.contentKind, fromTheTop: false) }
            // Nor does Back: the screen it leaves went after this one, and the
            // next Back returned to it, then here again, without end.
            search(recordingOrigin: !fromHome && !returning)
        case .favorites: enterFavorites()
        case .settings: openSettings()
        }
        recordPlace()
    }

    /// Remembers the screen being shown, for Back.
    private func recordPlace() {
        guard page != .home, let place = FluxDockItem(focusID: currentDockID) else { return }
        deskHistory.visit(place)
    }

    /// Back first closes what is open in the screen. Then, from inside the
    /// screen, it hands the remote to Back on the bar, where the home screen
    /// and the dock stand beside it: "touche retour sors de la grille film
    /// séries etc vers contrôles bouton précédent" (David, 26/11). From the
    /// bar it shows the screen that came before this one, as the Back of a
    /// web browser does, down to the home screen. A setting keeps the Back
    /// that leaves at once, and on a Mac the one that shows the plan.
    func deskBack() {
        if page == .catalogue {
            if showingLiveGuide && library.contentKind == .live && !library.searchScreen && !favoritesMode && guideController.active {
                if guideController.handle(.back) { return }
            }
            if sidebarCountries { closeCountries(); return }
            if newListKind != nil || renamingList || confirmingListDeletion {
                newListKind = nil; renamingList = false; confirmingListDeletion = false
                return
            }
            #if os(macOS)
            if zoneMode { deskLeaveScreen(); return }
            #endif
        }
        switch backBehavior {
        case .bar:
            if takeRemoteToBack() { return }
        case .plan:
            #if os(macOS)
            if page == .catalogue, deskZones.count > 1, deskZone(of: focusID) != .dock { openZones(); return }
            #endif
        case .leave:
            break
        }
        deskLeaveScreen()
    }

    /// Hands the remote, or the keys, to Back from inside the screen, and
    /// remembers where it was: the way back into the screen leads there.
    /// False on the bar itself, or where no Back stands to take it.
    private func takeRemoteToBack() -> Bool {
        guard page == .catalogue, !library.sources.isEmpty, heldItem == nil else { return false }
        #if os(tvOS)
        // What last held the remote; nil for a control with a focus of its
        // own, the field of the search or a row of the settings.
        let here = deskEdges.last
        #else
        let here = focusID
        #endif
        if let here, here == DeskZone.backID || here == DeskZone.homeID || deskZone(of: here) == .dock { return false }
        // "sors de la grille film séries etc" (David, 26/11): in a catalogue,
        // from its grid only; the column, the search and the preview are one
        // press from the bar already, and Back leaves from them at once.
        if page == .catalogue, deskZone(of: here) != .content { return false }
        if let here { dockReturnFocus = here }
        #if os(tvOS)
        searchFocus = false; liveGroupSearchFocus = false
        handEdge(to: DeskZone.backID)
        #else
        searchFocus = false
        focusID = DeskZone.backID
        #endif
        return true
    }

    /// Closes the list of countries or languages, back on the button that
    /// opened it. When the selected row disappears, tvOS can give the remote
    /// to Back while the button that opened the list is mounting again.
    private func closeCountries() {
        sidebarCountries = false
        focusID = "countries"
        #if os(tvOS)
        liveGroupSearchFocus = false
        holdRemote(on: "countries") {
            page == .catalogue && !sidebarCountries && !deskCovered && focusID == "countries"
        }
        #else
        Task { @MainActor in
            await Task.yield()
            guard !sidebarCountries, page == .catalogue, focusID == "countries" else { return }
            liveGroupSearchFocus = false
            systemFocus = "countries"
        }
        #endif
    }

    /// Shows the screen that came before this one, down to the home screen.
    func deskLeaveScreen() {
        zoneMode = false
        guard let current = FluxDockItem(focusID: currentDockID) else { showHome(); return }
        if let previous = deskHistory.leave(current), previous != current {
            dockAction(previous, returning: true)
        } else {
            showHome(returningFrom: current)
        }
    }

    /// Screen that Back shows — nil is the home screen — and its name.
    private var deskBackPlace: FluxDockItem? {
        FluxDockItem(focusID: currentDockID).flatMap { deskHistory.previous(from: $0) }
    }
    private var deskBackTarget: String { deskBackPlace?.title ?? "Accueil" }
    var deskBackTitle: String { InterfaceLanguage.format("Retour : %@", InterfaceLanguage.text(deskBackTarget)) }

    // MARK: Zones

    /// Control that receives the selection when a zone is entered; nil when
    /// the screen does not offer that zone.
    func deskZoneEntry(_ zone: DeskZone) -> String? {
        guard !library.sources.isEmpty, page == .catalogue, heldItem == nil else { return nil }
        switch zone {
        case .dock: return dockVisible ? currentDockID : nil
        case .top: return DeskZone.searchID
        case .column:
            let ids = deskSidebarIDs
            return ids.contains(deskScopeID) ? deskScopeID : ids.first
        case .content: return visibleSlice.item(id: previewID)?.id ?? displayedItems.first?.id
        // Beside the channels stood the actions of their preview, until the
        // 0.9.17: the preview stands in the tile of the channel since.
        case .actions: return nil
        }
    }
    private var deskZones: [DeskZone] { DeskZone.allCases.filter { deskZoneEntry($0) != nil } }
    private func deskZone(of id: String?) -> DeskZone? {
        guard let id else { return nil }
        if FluxDockItem(focusID: id) != nil || DockEntry.isShelfID(id) { return .dock }
        if isDeskSidebarID(id) { return .column }
        if focusRows.contains(where: { $0.contains(id) }) { return .top }
        // The keys under the last row belong to the table.
        return visibleSlice.item(id: id) == nil ? nil : .content
    }

    private func openZones() {
        let zones = deskZones
        zoneFocus = deskZone(of: focusID).flatMap { zones.contains($0) ? $0 : nil }
            ?? (zones.contains(.content) ? .content : zones.first ?? .dock)
        zoneMode = true
    }

    /// Leaves the compass where the selection was.
    func closeZones() { zoneMode = false }

    private func enterZone(_ zone: DeskZone) {
        zoneMode = false
        guard let id = deskZoneEntry(zone) else { return }
        if zone == .content, let item = visibleSlice.item(id: id) { revealCatalogItem(id); setPreview(item) }
        #if os(tvOS)
        // The field of the search has a focus of its own on a television.
        if zone == .top { focusSearchField(); return }
        searchFocus = false; liveGroupSearchFocus = false
        // The row of the column that stands for what is shown, wherever it is.
        if zone == .column { enterColumn(on: id); return }
        focusID = id
        // The control may be far down a list or just back on screen: it is
        // brought into view and asked until it says it has the remote.
        sendRemote(to: id, reader: zone == .content ? scrolls.pane : nil) {
            page == .catalogue && !deskCovered && focusID == id
        }
        #else
        focusID = id
        systemFocus = id
        #endif
    }

    /// The zone that holds the remote, or the selection of the keyboard.
    private var deskCurrentZone: DeskZone? {
        if searchFocus { return .top }
        if liveGroupSearchFocus { return .column }
        #if os(tvOS)
        return deskZone(of: systemFocus) ?? deskZone(of: focusID)
        #else
        return deskZone(of: focusID)
        #endif
    }

    /// One arrow jumps into the neighbouring zone; OK stays; Back leaves the screen.
    func handleZones(_ action: RemoteAction) {
        switch action {
        case .up, .down, .left, .right:
            let target = DeskZoneMap.move(from: zoneFocus, action: action, available: deskZones, dock: dockPosition)
            if target != zoneFocus { enterZone(target) }
        case .select, .playPause: closeZones()
        case .back: deskLeaveScreen()
        case .home: zoneMode = false; showHome()
        case .search: zoneMode = false; search()
        default: closeZones()
        }
    }

    /// One key enters the next zone of the screen: Tab on a keyboard,
    /// Lecture/Pause on the remote of a television. A long list keeps the
    /// line of the search and the bar many presses away; this key goes round
    /// the screen as the hands of a clock: from the content to the actions
    /// on its right, the bar, the column, the search, and back to the title
    /// that was left.
    func cycleZone(forward: Bool) -> Bool {
        #if os(macOS)
        if page == .settings, heldItem == nil, !modalOpen, dockFan == nil { return settingsHop(forward: forward) }
        #endif
        guard page == .catalogue, heldItem == nil, !modalOpen, !deskCovered, dockFan == nil else { return false }
        let current = zoneMode ? zoneFocus : deskCurrentZone
        guard let next = DeskZoneMap.hop(from: current, forward: forward, available: deskZones) else { return false }
        remoteNavigationActive = true
        enterZone(next)
        return true
    }

    /// An arrow held with Command goes straight to the zone on that side.
    func jumpZone(_ action: RemoteAction) -> Bool {
        #if os(macOS)
        if page == .settings, heldItem == nil, !modalOpen, dockFan == nil {
            let keys = settingsKeys
            remoteNavigationActive = true
            if action == dockPosition.outward, dockVisible { keys.leave(); focusID = FluxDockItem.settings.focusID; return true }
            if action == .left { keys.enterPages(); if keys.focus != nil { focusID = nil }; return keys.focus != nil }
            if action == .right, keys.enterContent() { focusID = nil; return true }
            return false
        }
        #endif
        guard page == .catalogue, heldItem == nil, !modalOpen, !deskCovered, dockFan == nil else { return false }
        let zones = deskZones
        let wanted: [DeskZone]
        switch action {
        case .up: wanted = [.top]
        case .down: wanted = [.dock]
        case .left: wanted = [.column]
        case .right: wanted = deskCurrentZone == .content ? [.actions, .content] : [.content]
        default: return false
        }
        guard let zone = wanted.first(where: zones.contains) else { return false }
        remoteNavigationActive = true
        enterZone(zone)
        return true
    }

    #if os(macOS)
    /// The keys of a Mac on the settings, as the remote of a television
    /// walks them. From the dock, the way into the screen enters the column
    /// on the page shown; there the arrows go from control to control and
    /// show each page of the column, OK does what a click does, and past the
    /// last control toward the dock the keyboard returns to the dock.
    func settingsKeyboard(_ action: RemoteAction, fresh: Bool = false) -> Bool {
        let keys = settingsKeys
        if let id = focusID, keys.focus == nil, id == DeskZone.backID || id == DeskZone.homeID {
            switch action {
            case .left: focusID = DeskZone.backID
            case .right: focusID = DeskZone.homeID
            case .down: keys.enterPages(); focusID = nil
            case .select:
                if id == DeskZone.backID { back() } else { showHome() }
            default: return false
            }
            return true
        }
        guard keys.focus != nil else {
            // From the bar, the way into the screen enters the column, and
            // so does a fresh press away from it: the top of these pages.
            let entering = action == dockPosition.inward || (fresh && action == dockPosition.outward)
            guard entering, dockVisible, dockFan == nil,
                  let id = focusID, dockEntryIDs().contains(id) else { return false }
            keys.enterPages()
            guard keys.focus != nil else { return false }
            focusID = nil
            return true
        }
        switch action {
        case .up, .down, .left, .right:
            if let next = keys.neighbour(action) { keys.place(next) }
            else if keys.onPages, action == .up || (action == .left && fresh) {
                keys.leave(); focusID = DeskZone.backID
            }
            else if action == dockPosition.outward, dockVisible { keys.leave(); focusID = FluxDockItem.settings.focusID }
            // No key without effect: a fresh press at an edge goes to Back
            // when it leads left, and to the dock any other way.
            else if fresh, dockVisible,
                    let target = FluxDockNavigation.beyond(nil, action: action, position: dockPosition,
                                                           dockIDs: dockEntryIDs(),
                                                           preferredDockID: FluxDockItem.settings.focusID,
                                                           backID: DeskZone.backID, topID: nil) {
                keys.leave(); focusID = target
            }
            return true
        case .select:
            keys.activate()
            return true
        case .options:
            // The settings have no title to keep.
            return true
        default:
            return false
        }
    }

    /// Tab on the settings: the column, the page, then the dock.
    func settingsHop(forward: Bool) -> Bool {
        let keys = settingsKeys
        remoteNavigationActive = true
        var zone = keys.focus == nil ? 2 : keys.onPages ? 0 : 1
        for _ in 0..<3 {
            zone = (zone + (forward ? 1 : 2)) % 3
            switch zone {
            case 0:
                keys.enterPages()
                if keys.focus != nil { focusID = nil; return true }
            case 1:
                if keys.enterContent() { focusID = nil; return true }
            default:
                if dockVisible { keys.leave(); focusID = FluxDockItem.settings.focusID; return true }
            }
        }
        return false
    }
    #endif

    /// Frame of a zone while Back shows the zones of the screen.
    @ViewBuilder func zoneFrame(_ zone: DeskZone, radius: CGFloat, outset: CGFloat = 0, labelled: Bool = true) -> some View {
        if zoneMode, deskZoneEntry(zone) != nil {
            let active = zoneFocus == zone
            let shape = RoundedRectangle(cornerRadius: radius + outset, style: .continuous)
            shape.strokeBorder(FluxSelection.frame(active, otherwise: Color.white.opacity(0.30)), lineWidth: active ? FluxSelection.line : 1)
                .background(.selectionFrame.opacity(active ? 0.10 : 0), in: shape)
                .overlay(alignment: .topTrailing) {
                    if active && labelled {
                        Text(InterfaceLanguage.text(zone.title).uppercased()).font(Desk.font(.caption2, .heavy)).tracking(1.2)
                            .foregroundStyle(.selectionInk).padding(.horizontal, Desk.pt(9)).padding(.vertical, Desk.pt(4))
                            .background(.selectionFill, in: Capsule()).padding(Desk.pt(8))
                    }
                }
                .padding(-outset)
                .allowsHitTesting(false)
                .transition(.opacity)
        } else if zone != .content, partLit(zone) {
            // "vire ce cadre sur le tableau jaquette film series tv, direct le
            // jaquette c ok" (David, 2/12): the sleeves and the tiles show
            // where the remote is themselves. The edge stays on the column
            // and on the line above the catalogue, which have no such mark.
            DeskPanelGlint(radius: radius + outset, accent: themeAccent, sweeps: panelGlint == .glint)
                .padding(-outset)
                .transition(.opacity)
        }
    }

    /// The part that holds the remote shows it by a discreet edge, outside
    /// the plan of Back; the dock shows its own selection.
    func partLit(_ zone: DeskZone) -> Bool {
        panelGlint != .off && !zoneMode && focusShown && page == .catalogue && zone != .dock
            && litPart == zone && deskZoneEntry(zone) != nil
    }

    /// The compass of the zones: where each arrow leads, and where Back returns.
    private var zoneCaption: some View {
        let zones = deskZones
        let moves: [(RemoteAction, String)] = [(.up, "arrow.up"), (.left, "arrow.left"), (.right, "arrow.right"), (.down, "arrow.down")]
        let reachable = moves.compactMap { action, symbol -> (String, String)? in
            let target = DeskZoneMap.move(from: zoneFocus, action: action, available: zones, dock: dockPosition)
            return target == zoneFocus ? nil : (symbol, target.title)
        }
        return HStack(spacing: Desk.pt(18)) {
            ForEach(reachable, id: \.0) { symbol, name in
                Label(name, systemImage: symbol).font(Desk.font(.callout, .semibold))
            }
            Rectangle().fill(.white.opacity(0.25)).frame(width: 1, height: Desk.pt(20))
            Label("Retour : \(deskBackTarget)", systemImage: "chevron.backward")
                .font(Desk.font(.callout, .medium)).foregroundStyle(themeAccent)
        }
        .padding(.horizontal, Desk.pt(22)).frame(height: Desk.pt(46))
        .fluxWindow(radius: Desk.pt(23))
        .shadow(color: .black.opacity(0.4), radius: 16, y: 8)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .center)
        .allowsHitTesting(false)
        .transition(.opacity)
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Parties de l’écran. " + reachable.map { "\($0.1)" }.joined(separator: ", ") + ". Retour pour \(deskBackTarget).")
    }

    /// - Parameter place: what stood above the bar, where it was not `origin`.
    func showHome(returningFrom origin: FluxDockItem? = nil, at place: HomePlace? = nil, waited: Bool? = nil) {
        guard !library.sources.isEmpty else { return }
        let waited = waited ?? (homeWaits || showsHome)
        cancelShortcut()
        cancelBrowsingRestore()
        homeReturn = nil
        cancelEntrance()
        if page == .series || page == .player || heldItem != nil { home() }
        searchFocus = false; liveGroupSearchFocus = false; showingSearch = false; sidebarCountries = false
        showingLiveGuide = false; guideController.leave()
        newListKind = nil; renamingList = false; confirmingListDeletion = false
        // A list opened from the favourites belongs to that destination.
        if favoritesMode { favoritesMode = false; library.selectedPresetID = nil; library.favoriteDockSectionID = nil }
        library.leaveSearchScreen()
        livePreview.stop()
        library.flushBrowsingPreferences()
        deskHistory.reset()
        homeHover = nil; homeTileHover = nil; dockFan = nil
        opensFromTheTop = false
        let destination = origin ?? FluxDockItem(kind: library.contentKind)
        if destination != .live { library.wantProgrammes(for: []) }
        page = .home
        homeMemory.follow?.cancel(); homeMemory.follow = nil
        homeDestination = destination
        keepHomePlace(place ?? .destination(destination))
        // A home screen that comes anew has one shelf to make: the others come
        // when their icon is pointed at.
        if !waited { homeMemory.recency = [shownPlace]; homeVisited = [shownPlace] }
        // What stood above an icon of the user comes back with that icon:
        // the destination, selected, brought its own shelf in its place.
        let icon = place.flatMap { place in
            place.destination == nil ? dockLayout(hero: true).arrangement.entries.first { HomePlace($0) == place }?.id : nil
        } ?? destination.focusID
        focusID = icon
        systemFocus = focusID
        #if os(tvOS)
        holdRemote(on: icon) { showsHome && !modalOpen && focusID == icon }
        #endif
    }

    private func showSection(_ kind: IPTVMediaKind, fromTheTop opening: Bool = true) {
        columnGridRequest = nil
        homeReturn = nil
        let leavingFavorites = favoritesMode, fromHome = page == .home
        #if os(tvOS)
        // From the home screen the remote is on an icon that the dock of
        // the section shows too, under the same name: the focus does not
        // change, and nothing would tell the catalogue that the remote is
        // there to be handed to its first title. Another section than
        // the last one opened with the remote left on its icon.
        if fromHome { browserHasEnteredFocus = true }
        #endif
        newListKind = nil; renamingList = false; confirmingListDeletion = false
        favoritesMode = false
        sidebarCountries = false
        if kind != .live { showingLiveGuide = false; guideController.leave() }
        // Its tiles show no programme, and the shelf of the home screen that did is gone: only
        // the guide asks for them.
        if !showingLiveGuide { library.wantProgrammes(for: []) }
        // The section shows again what it showed before the search.
        library.leaveSearchScreen()
        // "quand il charge le tableau film ou serie il doit rester sur le
        // premier en haut a gauche pas en plein milieu de la seconde ligne a
        // chaque fois" (David, 1/12): the films and the series open on their
        // first title. The television opens on the channel it was left on,
        // and Back shows a section again where it was left, as the Back of a
        // browser does (David, 26/11).
        let fromTheTop = opening && kind != .live
        if library.contentKind == kind {
            home()
            opensFromTheTop = fromTheTop
            if fromTheTop { library.browseItemID = nil }
            // A television always puts the remote back in its content.
            #if os(tvOS)
            restoreBrowsingContext()
            #else
            if fromHome { restoreBrowsingContext() }
            #endif
        } else { changeKind(kind, fromTheTop: fromTheTop) }
        #if os(tvOS)
        // home() names the section shown before the change of kind. Where no
        // catalogue takes the remote (no list yet, a list that failed), it
        // went back to that icon, and a second OK opened the section left
        // again (simulator, 13/12): it stays on the icon chosen.
        if !pendingBrowseRestore {
            let chosen = library.sources.isEmpty ? "add-source" : emptyCatalogFocus
            handDeskFocus(to: chosen)
        }
        #endif
        // A list opened from the favourites belongs to that destination; the
        // section itself opens on its whole catalogue.
        if leavingFavorites { library.selectedPresetID = nil; library.favoriteDockSectionID = nil }
        #if !os(tvOS)
        focusID = screenKeysEntry
        #endif
    }

    /// Where the keys of a Mac stand when a screen opens: on its icon in the
    /// dock, or, without the dock, on Back at the top of its column.
    private var screenKeysEntry: String { dockShown ? currentDockID : DeskZone.backID }

    func openSettings(_ destination: PlaybackSettingsView.Page? = nil, editing: PlaybackSettingsView.SourceEditor? = nil, folderID: String? = nil) {
        cancelShortcut()
        newListKind = nil; renamingList = false; confirmingListDeletion = false
        homeReturn = nil
        cancelEntrance()
        if page == .series || heldItem != nil { home() }
        searchFocus = false; liveGroupSearchFocus = false; sidebarCountries = false
        showingLiveGuide = false; guideController.leave()
        library.wantProgrammes(for: [])
        library.leaveSearchScreen()
        livePreview.stop()
        settingsRequest = DeskSettingsRequest(page: destination, sourceEditor: editing, folderID: folderID)
        page = .settings
        // The control that held the keyboard focus leaves with its screen.
        // Without the dock the keys enter the page, as from the remote.
        focusID = dockShown ? FluxDockItem.settings.focusID : nil
        #if !os(tvOS)
        // On a television the settings take the remote on their own pages.
        systemFocus = focusID
        #endif
        #if os(macOS)
        // Opened from the keyboard, they take it too, on the page shown.
        settingsKeys.leave()
        settingsKeys.entering = remoteNavigationActive || !dockShown
        if remoteNavigationActive { focusID = nil }
        #endif
        recordPlace()
    }

    func enterFavorites() {
        cancelShortcut()
        #if os(tvOS)
        if page == .home { browserHasEnteredFocus = true }
        #endif
        if page != .catalogue || heldItem != nil { home() }
        sidebarCountries = false
        showingLiveGuide = false; guideController.leave()
        library.wantProgrammes(for: [])
        library.leaveSearchScreen()
        favoritesMode = true
        if library.selectedPresetID == nil, library.favoriteDockSectionID == nil {
            let kinds = [library.contentKind] + IPTVMediaKind.allCases.filter { $0 != library.contentKind }
            let filled = kinds.lazy.compactMap { kind in library.presets.lists(for: kind).first(where: { (library.favoriteCount($0) ?? 0) > 0 }) }.first
            if let target = filled ?? library.presets.lists(for: library.contentKind).first { selectFavoriteList(target) }
        }
        #if os(tvOS)
        // The remote goes to the first title of the list, as in a section.
        restoreBrowsingContext()
        #else
        focusID = screenKeysEntry
        systemFocus = focusID
        #endif
        recordPlace()
    }

    private func selectFavoriteList(_ preset: FavoritePreset) {
        newListKind = nil; renamingList = false; confirmingListDeletion = false
        if library.contentKind != preset.kind { changeKind(preset.kind) }
        favoritesMode = true
        continueOnly = false; group = nil
        library.favoriteDockSectionID = nil
        library.selectedPresetID = preset.id
        clearPreview(); resetCatalogWindow()
    }

    /// What the bar keeps is found among the favourites too: under each
    /// kind, after its lists, the sections and the folders of the dock
    /// that keep titles of that kind.
    static let favoriteShelfPrefix = "favorite-shelf-"
    func favoriteShelfID(_ kind: IPTVMediaKind, _ sectionID: String?) -> String? {
        sectionID.map { "\(Self.favoriteShelfPrefix)\(kind.rawValue)-\($0)" }
    }
    /// The sections and folders of the dock with titles of a kind, for the
    /// source in use, counted at any depth, and how many. The one shown
    /// among the favourites stays in the column even when it holds none of
    /// the kind, so a folder opened from its fan never disappears (David, 6/12).
    func favoriteShelves(_ kind: IPTVMediaKind) -> [(section: DockSection, count: Int)] {
        let shown = library.favoriteDockSectionID
        return library.visibleDockShelf.tree.compactMap { node in
            let count = library.visibleDockShelf.titles(under: node.section.id, sourceID: library.selectedSourceID)
                .filter { $0.kind == kind }.count
            return count > 0 || node.section.id == shown ? (node.section, count) : nil
        }
    }
    private func favoriteShelfRow(_ id: String) -> (section: DockSection, kind: IPTVMediaKind)? {
        for kind in IPTVMediaKind.allCases {
            let prefix = "\(Self.favoriteShelfPrefix)\(kind.rawValue)-"
            guard id.hasPrefix(prefix) else { continue }
            let sectionID = String(id.dropFirst(prefix.count))
            let shelf = library.visibleDockShelf
            guard let section = shelf.section(id: sectionID),
                  sectionID == library.favoriteDockSectionID ||
                  shelf.titles(under: sectionID, sourceID: library.selectedSourceID).contains(where: { $0.kind == kind })
            else { return nil }
            return (section, kind)
        }
        return nil
    }
    private func selectFavoriteShelf(_ section: DockSection, kind: IPTVMediaKind) {
        newListKind = nil; renamingList = false; confirmingListDeletion = false
        if library.contentKind != kind { changeKind(kind) }
        favoritesMode = true
        continueOnly = false; group = nil
        library.selectedPresetID = nil
        library.favoriteDockSectionID = section.id
        clearPreview(); resetCatalogWindow()
    }

    func deskActivate(_ id: String) -> Bool {
        if let item = FluxDockItem(focusID: id) { dockAction(item); return true }
        if DockEntry.isShelfID(id) {
            let plan = dockPlan(hero: showsHome)
            if id == DockEntry.fanAllID { openDockFanList() }
            else if id.hasPrefix(DockEntry.fanPrefix) {
                if let row = dockFanModel(plan)?.rows.first(where: { $0.id == id }) { openFanRow(row) }
            }
            else if let entry = plan.arrangement.entry(id: id) { dockActivate(entry) }
            return true
        }
        if id.hasPrefix("favorite-list-") {
            if let preset = library.displayList(id: String(id.dropFirst("favorite-list-".count))) { selectFavoriteList(preset) }
            return true
        }
        if id.hasPrefix(Self.favoriteShelfPrefix) {
            if let row = favoriteShelfRow(id) { selectFavoriteShelf(row.section, kind: row.kind) }
            return true
        }
        if id == DeskZone.backID { deskLeaveScreen(); return true }
        if id == DeskZone.homeID { showHome(); return true }
        if favoriteListKeys.contains(id) {
            actOnFavoriteList(id)
            #if os(macOS)
            // The keys that answer stand where the one just pressed did.
            if !favoriteListKeys.contains(id), !renamingList, let next = favoriteListKeys.first {
                focusID = next
                Task { @MainActor in
                    await Task.yield()
                    if focusID == next { systemFocus = next }
                }
            }
            #endif
            return true
        }
        // The panels that fold away, and the keys under the last row of a page (0.9.12).
        if let panel = DeskPanel.allCases.first(where: { $0.foldID == id }) { setDeskPanel(panel, folded: true); return true }
        if let panel = DeskPanel.allCases.first(where: { $0.unfoldID == id }) { setDeskPanel(panel, folded: false); return true }
        if id == DeskZone.searchID { search(); return true }
        if let kind = IPTVMediaKind.allCases.first(where: { Self.searchKindID($0) == id }) { searchIn(kind); return true }
        if id.hasPrefix(Self.searchRecentPrefix) {
            if let index = Int(id.dropFirst(Self.searchRecentPrefix.count)), library.recentSearches.indices.contains(index) {
                searchAgain(library.recentSearches[index])
            }
            return true
        }
        if id == Self.searchClearID { clearSearch(); return true }
        if let focus = HomeTileFocus(id) {
            if let tile = homeShelves.shelves[focus.place]?.tile(id: focus.tile) { openHomeTile(tile) }
            return true
        }
        if id == "live-guide" { openOrToggleLiveGuide(); return true }
        if id == "countries-back" { closeCountries(); return true }
        if id == "countries-find" { showingCountries = true; return true }
        if id.hasPrefix("favorite-new-"), let kind = IPTVMediaKind(rawValue: String(id.dropFirst("favorite-new-".count))) {
            beginNewList(kind); return true
        }
        if id == "country-all" { selectLiveCountry(nil); return true }
        if id.hasPrefix("country-") { selectLiveCountry(String(id.dropFirst("country-".count))); return true }
        return false
    }

    // MARK: Keyboard and remote

    private var deskSidebarIDs: [String] {
        guard page == .catalogue, !library.sources.isEmpty else { return [] }
        if library.searchScreen { return searchSidebarIDs }
        if favoritesMode {
            return IPTVMediaKind.allCases.flatMap { kind in
                library.presets.lists(for: kind).map { "favorite-list-\($0.id)" } + ["favorite-new-\(kind.rawValue)"]
                    + library.autoLists.filter { $0.kind == kind }.map { "favorite-list-\($0.id)" }
                    + favoriteShelves(kind).compactMap { favoriteShelfID(kind, $0.section.id) }
            }
        }
        // A folded column is the key that unfolds it.
        if columnFolded { return [DeskPanel.column.unfoldID] }
        if sidebarCountries && facetAvailable {
            return ["countries-back", "countries-find", "country-all"] + facetEntries.map { "country-\($0.code)" }
        }
        var ids = facetAvailable ? ["countries", "group-all"] : ["group-all"]
        if library.contentKind == .live { ids.append("live-guide") }
        ids.append(contentsOf: library.currentPresets.map { "live-preset-\($0.id)" })
        if library.contentKind == .movie { ids.append("continue-only") }
        ids.append("live-manage-lists")
        ids.append(contentsOf: liveGroups.map { "live-category-\($0)" })
        return ids
    }
    /// Whether `id` is a row of the navigation column, as `deskSidebarIDs`
    /// would say, without naming every row: a press of the remote asked it
    /// several times, and the column names every category of a subscription.
    private func isDeskSidebarID(_ id: String) -> Bool {
        guard page == .catalogue, !library.sources.isEmpty else { return false }
        if library.searchScreen { return searchSidebarIDs.contains(id) }
        if favoritesMode {
            if id.hasPrefix("favorite-list-") {
                let key = String(id.dropFirst("favorite-list-".count))
                return library.presets.list(id: key) != nil || library.autoLists.contains { $0.id == key }
            }
            if id.hasPrefix("favorite-new-") {
                return IPTVMediaKind(rawValue: String(id.dropFirst("favorite-new-".count))) != nil
            }
            return id.hasPrefix(Self.favoriteShelfPrefix) && favoriteShelfRow(id) != nil
        }
        if columnFolded { return id == DeskPanel.column.unfoldID }
        if sidebarCountries && facetAvailable {
            if id == "countries-back" || id == "countries-find" || id == "country-all" { return true }
            guard id.hasPrefix("country-") else { return false }
            let code = id.dropFirst("country-".count)
            return library.contentKind == .live ? library.liveCountries.contains { $0.code == code }
                : library.mediaLanguages.contains { $0.code == code }
        }
        switch id {
        case "countries": return facetAvailable
        case "live-guide": return library.contentKind == .live
        case "group-all", "live-manage-lists": return true
        case "continue-only": return library.contentKind == .movie
        default: break
        }
        if id.hasPrefix("live-preset-") {
            let preset = id.dropFirst("live-preset-".count)
            return library.currentPresets.contains { $0.id == preset }
        }
        guard id.hasPrefix("live-category-") else { return false }
        let name = id.dropFirst("live-category-".count)
        let term = groupSearch.trimmingCharacters(in: .whitespacesAndNewlines)
        return groups.contains { $0 == name } && (term.isEmpty || library.groupTitle(String(name)).localizedStandardContains(term))
    }
    /// Row of the navigation column that stands for the current selection.
    private var deskScopeID: String {
        if library.searchScreen { return Self.searchKindID(library.contentKind) }
        if favoritesMode {
            return favoriteShelfID(library.contentKind, library.favoriteDockSectionID)
                ?? library.selectedPresetID.map { "favorite-list-\($0)" } ?? deskSidebarIDs.first ?? "group-all"
        }
        if columnFolded { return DeskPanel.column.unfoldID }
        if sidebarCountries { return library.countryCode.map { "country-\($0)" } ?? "country-all" }
        if continueOnly { return "continue-only" }
        return liveScopeID
    }
    #if os(tvOS)
    /// Native focus moves within mounted strips; at their edge, resolve the
    /// neighbour by catalogue index and mount its strip before handing it focus.
    private func handleCatalogMove(_ direction: MoveCommandDirection, from id: String) {
        if FluxRemoteKeys.shared.receiveMove(direction) { return }
        guard page == .catalogue, heldItem == nil, !deskCovered, !modalOpen,
              !voiceOverEnabled, FluxPointerState.shared.movesSelection,
              focusID == id, FluxFocusLedger.shared.real == id,
              let index = visibleSlice.index(of: id) else { return }
        let action: RemoteAction
        switch direction {
        case .up: action = .up
        case .down: action = .down
        case .left: action = .left
        case .right: action = .right
        @unknown default: return
        }
        guard let target = deskContentMove(from: id, action), target != id else { return }
        if let next = visibleSlice.index(of: target), mountedBrowseFocusTargets.contains(target) {
            let physical = RemoteNavigation.gridNeighbour(index: index, count: visible.count, columns: columns,
                                                           horizontalRows: catalogHorizontalSpan, action: action)
            let across = catalogScrollAxis == .vertical ? (action == .up || action == .down)
                : (action == .left || action == .right)
            let clamped = across && index % catalogStripSpan != next % catalogStripSpan
            // A mounted ordinary neighbour belongs to UIKit. Intervene only
            // for a lazy destination, an incomplete strip, a wrap or an exit.
            if physical == next && !clamped { FluxProbe.hit("move-native"); return }
            FluxProbe.hit(clamped ? "move-clamped" : "move-off-grid")
        } else {
            FluxProbe.hit(visibleSlice.index(of: target) == nil ? "move-out" : "move-unmounted")
        }
        handEdge(to: target)
    }
    #endif

    private func deskContentMove(from current: String?, _ action: RemoteAction) -> String? {
        switch page {
        case .catalogue:
            if action == .down, current == "catalog-axis", let id = previewID ?? catalogAxisReturnID,
               visibleSlice.item(id: id) != nil { return id }
            return DeskNavigation.move(from: current, action: action, items: visibleSlice, columns: columns,
                                       sidebarIDs: deskSidebarIDs, preferredSidebarID: deskScopeID,
                                       preferredItemID: previewID, toolbar: focusRows, headerIDs: deskHeaderIDs,
                                       preferredToolbarID: "catalog-axis", horizontalRows: catalogHorizontalSpan)
        case .series, .player:
            return RemoteNavigation.move(from: current, action: action, rows: focusRows)
        case .settings, .home:
            return current
        }
    }

    /// The control at the top of the screen, where a fresh press from the
    /// bar away from the screen leads: the search of a catalogue, the first
    /// key of a series.
    private var deskTopID: String? {
        switch page {
        case .catalogue:
            return focusRows.contains(where: { $0.contains(DeskZone.searchID) }) ? DeskZone.searchID : focusRows.first?.first
        case .series: return focusRows.first?.first
        case .settings, .home, .player: return nil
        }
    }

    /// `fresh`: a press after a pause, which may cross an edge (`FluxPressCadence`).
    func deskMove(_ action: RemoteAction, fresh: Bool = false) -> String? {
        if page == .catalogue, fresh, action == .left, dockPosition != .leading,
           let id = focusID, isDeskSidebarID(id) {
            return sidebarCountries && !library.searchScreen && !favoritesMode && facetAvailable ? "countries-back" : DeskZone.backID
        }
        if page == .catalogue, heldItem == nil, !modalOpen, !deskCovered {
            if action == .right, let from = focusID, isDeskSidebarID(from), columnFoldable, !columnFolded {
                if showingLiveGuide && library.contentKind == .live && !library.searchScreen && !favoritesMode {
                    enterLiveGuideGrid()
                    return from
                }
                if let item = visibleSlice.item(id: previewID ?? library.browseItemID) ?? visible.first {
                    enterGridFromColumn(item)
                    return item.id
                }
            }
        }
        if let anchor = dockFan {
            // An open folder: the arrows walk its titles, from the
            // nearest to the bar; across them it closes and the bar goes on.
            let position: FluxDockPosition = showsHome ? .bottom : dockPosition
            let ids = dockFanModel(dockPlan(hero: showsHome))?.ids ?? []
            let further: RemoteAction = position.outward == .up ? .down : .up
            let nearer: RemoteAction = position.outward == .up ? .up : .down
            if let current = focusID, let index = ids.firstIndex(of: current) {
                if action == further { return ids[min(ids.count - 1, index + 1)] }
                if action == nearer, index > 0 { return ids[index - 1] }
                if action == nearer || (position.isVertical && action == position.outward) { return anchor }
                dockFan = nil; focusID = anchor
            } else if focusID == anchor, action == (position.isVertical ? position.inward : further), let first = ids.first {
                return first
            } else { dockFan = nil }
        }
        if showsHome {
            // The home screen is its bar: Left and Right walk it, and Up
            // and Down its rows when it has several.
            let plan = DockPlan(arrangement: dockLayout(hero: true).arrangement)
            let ids = plan.ids
            if let tile = HomeTileFocus(focusID) {
                guard let shelf = homeShelves.shelves[tile.place] else { return currentDockID }
                switch shelf.step(from: tile.tile, action, screens: homeMemory.screenRows, fresh: fresh) {
                case .tile(let next): return HomeTileFocus(tile.place, next).id
                case .above: return focusID
                case .below: return homeEntry(of: .bar, from: tile.id)
                case .stay: return focusID
                }
            }
            guard let focusID, ids.contains(focusID) else { return currentDockID }
            let rows = heroRows(plan).map { $0.entries.map(\.id) }
            if action == .up, rows.first?.contains(focusID) == true {
                if let tile = homeEntry(of: .shelf, from: focusID) { return tile }
                return focusID
            }
            if rows.count > 1 {
                let target = DockArrangement.move(from: focusID, action: action, rows: rows)
                // Along a row of several, past one end comes the other too.
                if fresh, target == focusID, action == .left || action == .right,
                   let row = rows.first(where: { $0.contains(focusID) }), row.count > 1 {
                    return action == .left ? row.last : row.first
                }
                return target
            }
            // One row: past one end comes the other.
            return FluxDockNavigation.move(from: focusID, action: action, position: .bottom, dockIDs: ids,
                                           preferredDockID: currentDockID, entryID: nil, fresh: fresh) { current, _ in current }
        }
        let dockIDs = dockVisible ? dockEntryIDs() : []
        let wasInDock = focusID.map(dockIDs.contains) ?? false
        let remembered = dockReturnFocus.flatMap { id -> String? in
            if visibleSlice.item(id: id) != nil || isDeskSidebarID(id) { return id }
            return focusRows.contains(where: { $0.contains(id) }) ? id : nil
        }
        // "ne pas laisser de fonctionnalité vide": at an edge of the screen a
        // fresh press goes to Back on the left and to the dock otherwise;
        // the bar goes round, and away from the screen leads to its top.
        let target = FluxDockNavigation.move(from: focusID, action: action, position: dockPosition, dockIDs: dockIDs,
                                             preferredDockID: currentDockID, entryID: remembered,
                                             backID: nil, topID: deskTopID, fresh: fresh) { current, direction in
            deskContentMove(from: current, direction)
        }
        if !wasInDock, let target, dockIDs.contains(target) { dockReturnFocus = focusID }
        return target
    }

    /// A panel folded away leaves a strip along its edge, with the key that unfolds it.
    var deskRailWidth: CGFloat { Desk.pt(56) }
    private var deskColumnWidth: CGFloat {
        columnFolded ? deskRailWidth : liveSidebarWidth
    }
    private var deskColumnGap: CGFloat { Desk.pt(8) }

    private func enterGridFromColumn(_ item: IPTVItem) {
        guard page == .catalogue, heldItem == nil, !modalOpen, !library.isFiltering else { return }
        columnGridRequest = nil
        searchFocus = false; liveGroupSearchFocus = false
        cancelBrowsingRestore()
        setPreview(item)
        revealCatalogItem(item.id)
        handDeskFocus(to: item.id)
    }
    /// The width that a bar on a side of the window takes from the screens.
    private var deskDockInset: CGFloat {
        guard deskReservesDock, dockPosition.isVertical else { return 0 }
        let metrics = FluxDockMetrics(dockPosition)
        let plate = measuredSideDockWidth ?? (metrics.cell.width + 2 * metrics.platePadding)
        return FluxDockMetrics.edgeMargin + plate + deskColumnGap
    }

    func updateDeskColumns(_ usable: CGFloat) {
        liveSidebarVisible = true
        // Without the bar a screen takes the whole window.
        let dock = deskDockInset
        deskWidth = usable - dock
        let content = deskWidth - catalogueSideInsets.leading - catalogueSideInsets.trailing - deskColumnWidth - deskColumnGap
        if library.contentKind == .live {
            // The tiles of the channels (0.9.18) are laid out in the frame
            // that holds them, as measured (`liveDeskChannels`), which keeps
            // the count of columns as it changes. Before it is measured: the
            // width the column leaves, under the line of the search.
            let area = liveChannelArea.width > 0 ? liveChannelArea
                : CGSize(width: content,
                         height: max(0, browserHeight - Desk.pt(80)))
            columns = liveTileLayout(area).columns
        } else {
            // Two whole rows of sleeves under the banner folded (0.9.17):
            // "une seule ligne c peu il faut au moins deux lignes de film et
            // compacte le haut limite" (David, 28/11). The cells narrow as
            // much as that asks, and keep that size when the story unfolds
            // over the first row. The size chosen for the cards only says how
            // many there are to begin with.
            let room = catalogueAreaHeight > 0 ? Double(catalogueAreaHeight - Self.bannerGap - selectionBannerFloor) : nil
            columns = catalogCells.columns(aim: Double(cardWidth), width: Double(content), room: room)
        }
    }

    /// Folds a panel of the section away, or unfolds it (0.9.12): "pour
    /// l'aperçu faut pouvoir le replier du coup, pareil pour liste de gauche,
    /// et aussi pour film serie" (David, 28/11). The remote goes on into the
    /// table when a panel folds, and into the panel when it opens again.
    func setDeskPanel(_ panel: DeskPanel, folded: Bool) {
        let kind = library.contentKind
        guard panel.exists(in: kind), columnFoldable else { return }
        let next = deskFolds.setting(panel, in: kind, folded: folded)
        guard next != deskFolds else { return }
        let change = {
            columnGridRequest = nil
            deskFolds = next
            updateDeskColumns(deskWidth + deskDockInset)
        }
        // A slow Apple TV lays the table out again at once rather than
        // drawing every picture of the way.
        if reduceMotion || !focusMotion { change() }
        else { withAnimation(.spring(response: 0.34, dampingFraction: 0.9), change) }
        let target: String
        if folded {
            // The title selected, on the page the new table gives it.
            guard let item = visibleSlice.item(id: previewID) ?? displayedItems.first else {
                // An empty table: the strip that stands for the panel.
                handDeskFocus(to: panel.unfoldID)
                return
            }
            revealCatalogItem(item.id)
            target = item.id
        } else {
            #if os(tvOS)
            enterColumn()
            #else
            focusID = deskScopeID
            if remoteNavigationActive { systemFocus = focusID }
            #endif
            return
        }
        handDeskFocus(to: target)
    }

    /// Gives the remote, or the selection of the keyboard, to a control the
    /// screen has just drawn.
    private func handDeskFocus(to id: String) {
        focusID = id
        #if os(tvOS)
        let shown = page
        if visibleSlice.item(id: id) != nil {
            sendRemote(to: id, reader: scrolls.pane) { page == shown && !deskCovered && focusID == id }
        } else {
            // A key that has just come on screen declines the remote until
            // it is drawn: it is asked again, as a title is.
            holdRemote(on: id) { page == shown && !deskCovered && focusID == id }
        }
        #else
        if visibleSlice.item(id: id) != nil { scrollCatalog(to: id, reader: scrolls.pane, opening: true) }
        if remoteNavigationActive { systemFocus = id }
        #endif
    }
}
#endif

#if os(macOS) || os(tvOS)
// MARK: - Home screen (Mac): the destinations in the middle of the window

extension FluxScreen {
    /// Destination that the home screen describes: under the pointer, else
    /// held by the keyboard, else the section used last.
    private var homeItem: FluxDockItem { homeDestination ?? FluxDockItem(kind: library.contentKind) }

    /// What stands in large above the bar.
    private var shownPlace: HomePlace { homePlace ?? .destination(homeItem) }

    /// The home screen describes the icon selected: a destination, what was
    /// watched last, or what a folder holds.
    private func followHome(_ id: String?) {
        guard let id else { return }
        if let tile = HomeTileFocus(id) { homeMemory.tiles[tile.place] = tile.tile; return }
        if let item = FluxDockItem(focusID: id) { showPlace(.destination(item), over: item); return }
        guard DockEntry.isShelfID(id), !id.hasPrefix(DockEntry.fanPrefix),
              let entry = dockLayout(hero: true).arrangement.entry(id: id) else { return }
        let place = HomePlace(entry)
        // Up leads to the title pointed at, or back to the one it was left on.
        if homeMemory.icon != id, let tile = homeTile(of: entry) { homeMemory.tiles[place] = tile }
        showPlace(place, over: entry.shortcut.map { FluxDockItem(kind: $0.kind) } ?? .favorites)
    }
    /// The tile of the title that an icon stands for, on the shelf above it.
    private func homeTile(of entry: DockEntry) -> String? {
        switch entry {
        case .resume(let shortcut), .recent(let shortcut): dockItem(shortcut)?.id
        case .shortcut(let shortcut, _): shortcut.id
        case .destination, .stack, .folder, .more: nil
        }
    }
    /// A shelf that is on the screen already comes at once. Another one is
    /// made when the remote rests on its icon: along a bar full of titles, an
    /// Apple TV HD made the covers of each that it only passed over.
    private func showPlace(_ place: HomePlace, over destination: FluxDockItem) {
        homeMemory.follow?.cancel(); homeMemory.follow = nil
        // Until an icon is pointed at, the shelf is that of the destination.
        if homePlace == nil { homePlace = shownPlace }
        if homeDestination != destination { homeDestination = destination }
        guard shownPlace != place else { return }
        guard !homeVisited.contains(place), place.destination == nil || FluxGraphics.device.modest else { keepHomePlace(place); return }
        homeMemory.awaited = place
        homeMemory.follow = Task { @MainActor in
            do { try await Task.sleep(nanoseconds: 140_000_000) } catch { return }
            settleHomePlace()
        }
    }
    /// The shelf of the icon selected, without waiting any longer for it.
    private func settleHomePlace() {
        guard homeMemory.follow != nil else { return }
        homeMemory.follow?.cancel(); homeMemory.follow = nil
        if page == .home { keepHomePlace(homeMemory.awaited) }
    }
    /// The shelves seen stay mounted, where they were left: those of the
    /// destinations, and the last three of what the user keeps in the bar.
    private func keepHomePlace(_ place: HomePlace) {
        let before = shownPlace
        for one in [before, place] {
            homeMemory.recency.removeAll { $0 == one }; homeMemory.recency.append(one)
        }
        let kept = Set(homeMemory.recency.filter { $0.destination == nil }.suffix(3))
        homeMemory.recency.removeAll { $0.destination == nil && !kept.contains($0) }
        var visited = homeVisited.filter { $0.destination != nil || kept.contains($0) }
        for one in [before, place] where !visited.contains(one) { visited.append(one) }
        if visited != homeVisited { homeVisited = visited }
        if homePlace != place {
            homeTileHover = nil
            homePlace = place
        }
    }

    // MARK: The shelf

    private enum HomePart { case shelf, bar }
    private func homePart(of id: String) -> HomePart { HomeTileFocus(id) == nil ? .bar : .shelf }
    /// Where a part of the home screen is entered from `origin`; nil where
    /// the system finds its way alone.
    private func homeEntry(of part: HomePart, from origin: String) -> String? {
        switch part {
        case .shelf:
            // Before the shelf of that icon has come: it comes now.
            settleHomePlace()
            if homePart(of: origin) == .bar { homeMemory.icon = origin }
            let place = shownPlace
            guard homeMemory.shown, let shelf = homeShelves.shelves[place] else { return nil }
            let tile = shelf.tile(id: homeMemory.tiles[place]) ?? shelf.first
            return tile.map { HomeTileFocus(place, $0.id).id }
        case .bar:
            let entries = dockLayout(hero: true).arrangement.entries, place = shownPlace
            // The icon that the remote came up from, if its shelf is still that one.
            if let icon = homeMemory.icon, let entry = entries.first(where: { $0.id == icon }), HomePlace(entry) == place { return icon }
            return entries.first { HomePlace($0) == place }?.id
                ?? (entries.contains { $0.id == homeItem.focusID } ? homeItem.focusID : currentDockID)
        }
    }
    /// Back leads from here to the bar of the home screen.
    var leavesHomePart: Bool { showsHome && focusID.map { homePart(of: $0) != .bar } ?? false }

    /// The tile of the shelf under the remote, the keys or the pointer.
    private var homeSelectedTile: HomeTile? {
        guard showsHome || homeWaits else { return nil }
        // The keys have the hand over a pointer that rests on another tile.
        if showsHome, let hover = homeTileHover, hover.place == shownPlace, !remoteNavigationActive {
            return homeShelves.shelves[hover.place]?.tile(id: hover.tile)
        }
        // Under the title that it opened, the screen still tells of its tile.
        guard let focus = showsHome ? HomeTileFocus(focusID) : homeReturn else { return nil }
        return homeShelves.shelves[focus.place]?.tile(id: focus.tile)
    }

    #if os(tvOS)
    /// A move of the remote along a shelf: the tiles show the focus
    /// themselves, and only what describes the selection is drawn again.
    private func moveQuietlyAtHome(to tile: HomeTileFocus) {
        livePreview.stop()
        browse.focusID = tile.id
        browse.handledFocusID = tile.id
        homeMemory.tiles[tile.place] = tile.tile
        browse.movedQuietly()
        browse.changed()
        if systemFocus != tile.id { systemFocus = tile.id }
        FluxPointerTargets.shared.focusedID = tile.id
        #if FLUX_CATALOG_UI_TESTING
        FluxPointerState.shared.benchFocus = tile.id
        #endif
    }
    #endif

    /// OK on a tile: a channel plays, a film or a series opens, what was left
    /// unfinished goes on, a search is made again, a page of the settings shows.
    private func openHomeTile(_ tile: HomeTile) {
        switch tile.content {
        case .title(let item):
            openHomeTitle(item, standingFor: tile.resume, resuming: tile.resume == nil ? item.kind == .live : tile.progress != nil,
                          from: HomeTileFocus(shownPlace, tile.id))
        case .query(let text):
            search(recordingOrigin: false, submitting: text)
        case .page(let name):
            openSettings(PlaybackSettingsView.Page(rawValue: name))
        }
    }
    /// - Parameter shortcut: the film, the season or the episode that its tile stands for.
    private func openHomeTitle(_ item: IPTVItem, standingFor shortcut: DockShortcut?, resuming: Bool, from origin: HomeTileFocus) {
        homeMemory.left = homeItem
        // What its tile was showing goes on in the player: the channel is
        // not asked for twice.
        if item.kind == .live, let playing = livePreview.takePlayingPlayer(for: item.id) { homeMemory.keepPicture(playing, of: item.id) }
        // Where a film begins is asked on the home screen, which stays.
        if resuming, item.kind == .movie, playback.resumeEnabled, let film = shortcut.map({ dockItem($0) }) ?? item,
           let seconds = playback.resumeSeconds(for: film) {
            resumeChoice = ResumeChoice(item: film, seconds: seconds, home: origin)
            return
        }
        if let shortcut { openShortcut(shortcut, resuming: resuming, from: origin) }
        else { openShortcut(DockShortcut(item: item), resuming: resuming, title: item, from: origin) }
    }
    /// Back from what a tile opened: the home screen, on that tile.
    /// - Parameter waited: whether it waited under that title, where that can no longer be told.
    private func returnsHome(waited: Bool? = nil) -> Bool {
        guard let tile = homeReturn else { return false }
        showHome(returningFrom: tile.place.destination ?? homeMemory.left, at: tile.place, waited: waited)
        refreshHomeShelves()
        screens.shelves = homeContents
        // A film that is over has left its shelf, and perhaps its icon the
        // bar: the remote stays on the icon whose shelf is shown.
        let there = shownPlace == tile.place && homeShelves.shelves[tile.place]?.tile(id: tile.tile) != nil
        if let target = there ? tile.id : homeEntry(of: .bar, from: tile.id) { restAtHome(on: target) }
        return true
    }
    private func restAtHome(on id: String) {
        focusID = id
        #if os(tvOS)
        holdRemote(on: id) { page == .home && focusID == id }
        #else
        systemFocus = id
        #endif
    }

    private func refreshHomeShelves() {
        screens.shelves = nil
        homeShelves.refresh(library, playback: playback,
                            language: InterfaceLanguage.current,
                            hidden: dockLayout(hero: true).arrangement.hidden)
    }
    /// What the shelves are made of, beside the list itself.
    fileprivate struct HomeContents: Equatable {
        let source: UUID?
        let revision: UUID
        let countryCodes: Set<String>
        let channelGroup: String?
        let loading: Bool
        let recents: [DockShortcut]
        /// The titles of the bar are among the favourites of their kind.
        let dock: [DockSection]
        let stacks: [String]
        let lists: [FavoritePreset]
        let queries: [String]
        let watched: Int
        let personalRevision: UUID
        /// The libraries that fill themselves, and where each is shown.
        let libraries: Int
        let chosen: AutoShelves
        /// What the bar has room for: the rest is in « Autres ».
        let room: Int
        let recentCount: Int
        let showsResume: Bool
        let language: String
    }
    private var homeContents: HomeContents {
        let shelf = library.visibleDockShelf
        return HomeContents(source: library.selectedSourceID, revision: library.browsingRevision,
                     countryCodes: library.countryCodes, channelGroup: library.contentKind == .live ? library.group : nil,
                     loading: library.isLoading,
                     recents: shelf.recents, dock: shelf.sections, stacks: shelf.stacks, lists: library.presets.lists, queries: library.recentSearches,
                     watched: playback.historyRevision, personalRevision: library.personalRevision,
                     libraries: library.autoRevision, chosen: library.autoShelves, room: heroLimit(of: .max), recentCount: dockRecentCount,
                     showsResume: dockShowsResume, language: InterfaceLanguage.current)
    }

    /// What the home screen says of the icon being pointed at: a
    /// destination and what it holds, or what the user keeps in the bar.
    private func homeHeadline(_ plan: DockPlan) -> HomeHeadline {
        if let tile = homeSelectedTile { return homeHeadline(of: tile) }
        let place = homePlaceHeadline(plan)
        return HomeHeadline(id: place.id, title: place.title, line: place.line)
    }
    private func homeHeadline(of tile: HomeTile) -> HomeHeadline {
        switch tile.content {
        case .title(let item) where item.kind == .live:
            let now = library.currentProgramme(for: item)
            let hours = now.map { "\($0.start.formatted(.dateTime.hour().minute())) – \($0.end.formatted(.dateTime.hour().minute()))" }
            return HomeHeadline(id: tile.id, title: item.name, line: now.map { "\(hours ?? "")  ·  \($0.title)" } ?? item.group, tile: tile, programme: now)
        case .title(let item):
            let name = MediaLanguage.bareTitle(of: item.name)
            guard tile.resume != nil, let progress = tile.progress else {
                // « ÉP. », the badge of an episode without a number, is a key.
                return HomeHeadline(id: tile.id, title: name, line: tile.resume?.badge.map(InterfaceLanguage.text) ?? "", tile: tile)
            }
            let seen = InterfaceLanguage.format("Reprendre · %lld %% vus", Int((progress * 100).rounded()))
            return HomeHeadline(id: tile.id, title: name, line: [tile.resume?.badge, seen].compactMap { $0 }.joined(separator: "  ·  "), tile: tile)
        case .query(let text):
            return HomeHeadline(id: tile.id, title: text, line: InterfaceLanguage.text("Refaire cette recherche"), tile: tile)
        case .page(let name):
            let page = PlaybackSettingsView.Page(rawValue: name)
            return HomeHeadline(id: tile.id, title: InterfaceLanguage.text(page?.title ?? name), line: InterfaceLanguage.text(page?.subtitle ?? ""), tile: tile)
        }
    }
    private func homePlaceHeadline(_ plan: DockPlan) -> (title: String, line: String, id: String) {
        // While the remote walks an open folder, its icon is the one.
        let pointed = homeHover ?? (focusID.map { $0.hasPrefix(DockEntry.fanPrefix) } == true ? dockFan : focusID)
        func kind(_ shortcut: DockShortcut) -> String {
            switch shortcut.target {
            case .channel: "Chaîne en direct"
            case .film: "Film"
            case .series: "Série"
            case .season: "Saison d’une série"
            case .episode: "Épisode"
            }
        }
        if let id = pointed, let entry = plan.arrangement.entry(id: id) {
            switch entry {
            case .destination: break
            case .shortcut(let shortcut, let section):
                let part = library.visibleDockShelf.section(id: section)?.name ?? InterfaceLanguage.text("Raccourcis")
                return (shortcut.title, InterfaceLanguage.format("%@ · %@", InterfaceLanguage.text(kind(shortcut)), part), id)
            case .resume(let shortcut):
                return (shortcut.title, InterfaceLanguage.format("Reprendre · %lld %% vus", Int((plan.progress ?? 0) * 2)), id)
            case .recent(let shortcut): return (shortcut.title, InterfaceLanguage.format("%@ · %@", InterfaceLanguage.text(kind(shortcut)), InterfaceLanguage.text("vu récemment")), id)
            case .stack(let listID):
                let list = library.displayList(id: listID)
                let count = list?.itemIDs.count ?? 0
                return (list?.name ?? InterfaceLanguage.text("Liste"), InterfaceLanguage.format("%@ · %@", InterfaceLanguage.text(list?.kind.frenchTitle ?? "Favoris"), countLabel(count, "titre", "titres")), id)
            case .folder(let sectionID):
                let count = library.visibleDockShelf.titles(under: sectionID, sourceID: library.selectedSourceID).count
                return (library.visibleDockShelf.section(id: sectionID)?.name ?? InterfaceLanguage.text("Dossier"),
                        InterfaceLanguage.format("Dossier du dock · %@", countLabel(count, "titre", "titres")), id)
            case .more:
                let count = plan.arrangement.hidden.count
                return (InterfaceLanguage.text("Autres raccourcis"), countLabel(count, "raccourci de plus", "raccourcis de plus"), id)
            }
        }
        let item = homeItem
        return (homeTitle(item), homeLine(item), item.focusID)
    }
    /// Recherche, Favoris and Réglages keep the room shown before them.
    private var homeRoomKind: IPTVMediaKind { homeItem.mediaKind ?? homeKind ?? library.contentKind }

    private var dockUnitPoint: UnitPoint {
        switch dockPosition {
        case .bottom: .bottom
        case .top: .top
        case .leading: .leading
        case .trailing: .trailing
        }
    }
    var homeTransition: AnyTransition {
        reduceMotion ? .opacity : .scale(scale: 0.3, anchor: dockUnitPoint).combined(with: .opacity)
    }

    /// The screen that the selected icon of the home screen opens.
    private var homeSpace: FluxSpace {
        switch homeItem {
        case .live: .live
        case .movie: .movie
        case .series: .series
        case .search: .search
        case .settings: .settings
        case .favorites: .favorites
        }
    }
    /// The home screen shows pictures of its own, or none, instead of
    /// those of the screen its selected icon opens.
    private var homeKeepsItsOwn: Bool {
        FluxBackdropChoices.reading(backdropChoices).plan(for: .home).mode != .automatic
    }
    /// The screens whose pictures stay mounted behind the window, decoded:
    /// those of the three kinds, and on the home screen those that its icons
    /// open. Pointing at an icon brings its pictures forward at once, and
    /// opening the screen keeps the very same view.
    private var mountedSpaces: [FluxSpace] {
        if showsWelcomeBackdrop { return [.home] }
        let kinds: [FluxSpace] = [.live, .movie, .series]
        if showsHome { return (homeKeepsItsOwn ? [.home] : []) + kinds + [.search, .favorites, .settings] }
        // A list that loads stands over the home screen, wherever it was asked for.
        let home: [FluxSpace] = loadingCovers && homeKeepsItsOwn ? [.home] : []
        return home + (kinds.contains(currentSpace) ? kinds : kinds + [currentSpace])
    }
    /// A destination under the pointer, or holding the remote or the keys.
    private var homePointsAtDestination: Bool {
        if homeTileHover != nil { return true }
        guard let id = homeHover ?? focusID else { return false }
        return FluxDockItem(focusID: id) != nil || HomeTileFocus(id) != nil
    }
    /// "au survol, sur ecran accueil, pour film serie etc, on affiche
    /// l'ecran de fond" (David, 27/11): a destination selected on the home
    /// screen shows the pictures of its screen, even when the home screen
    /// keeps its own. Those stay behind what is kept in the bar and its
    /// folders.
    private var shownSpace: FluxSpace {
        if showsWelcomeBackdrop { return .home }
        // Nothing is pointed at behind the loading panel.
        if loadingCovers { return homeKeepsItsOwn ? .home : showsHome ? homeSpace : FluxSpace(kind: library.contentKind) }
        guard showsHome else { return currentSpace }
        return homeKeepsItsOwn && !homePointsAtDestination ? .home : homeSpace
    }
    /// The media kind supplies the screen colours and fallback artwork.
    private func stageKind(_ space: FluxSpace) -> IPTVMediaKind {
        switch space {
        case .live: .live
        case .movie: .movie
        case .series: .series
        case .home, .search, .favorites, .settings: showsHome ? homeRoomKind : library.contentKind
        }
    }
    /// The pictures behind the screens, as the studio of the appearance
    /// sets them for each screen.
    var spaceStages: some View {
        let shown = shownSpace
        return ZStack {
            ForEach(mountedSpaces) { space in
                ZStack {
                    FluxBackdrop(theme: theme(for: stageKind(space)))
                    // Several screens mounted together share the memory of
                    // one picture in full size.
                    // An Apple TV HD keeps ready those of the three kinds only.
                    FluxSpaceStage(space: space, kind: stageKind(space), pixelLimit: 2560, active: space == shown,
                                   ahead: !FluxGraphics.device.modest || [.live, .movie, .series].contains(space))
                }
                .opacity(space == shown ? 1 : 0)
            }
        }
        .animation(stillMotion ? nil : .easeInOut(duration: 0.45), value: shown)
    }

    private func homeTitle(_ item: FluxDockItem) -> String {
        switch item {
        case .live: InterfaceLanguage.text("Télévision")
        case .movie: InterfaceLanguage.text("Films")
        case .series: InterfaceLanguage.text("Séries")
        case .search: InterfaceLanguage.text("Recherche")
        case .favorites: InterfaceLanguage.text("Favoris")
        case .settings: InterfaceLanguage.text("Réglages")
        }
    }

    private func homeLine(_ item: FluxDockItem) -> String {
        func count(_ kind: IPTVMediaKind, _ one: String, _ many: String) -> String {
            guard let value = library.catalogCount(kind) else { return "" }
            return countLabel(value, one, many)
        }
        switch item {
        case .live: return count(.live, "chaîne en direct", "chaînes en direct")
        case .movie: return count(.movie, "film", "films")
        case .series: return count(.series, "série", "séries")
        case .search:
            switch library.contentKind {
            case .live: return InterfaceLanguage.text("Trouver une chaîne")
            case .movie: return InterfaceLanguage.text("Trouver un film")
            case .series: return InterfaceLanguage.text("Trouver une série")
            }
        case .favorites:
            let lists = library.presets.lists
            let titles = lists.reduce(0) { $0 + $1.itemIDs.count }
            return InterfaceLanguage.format("%@ · %@", countLabel(lists.count, "liste", "listes"), countLabel(titles, "titre", "titres"))
        case .settings: return InterfaceLanguage.text("Sources, interface, dock et lecture")
        }
    }

    /// Where the home screen draws its bar and the name above it.
    struct HomeLayout {
        let scale: CGFloat
        let metrics: FluxDockMetrics
        /// From the top of the screen: where the name ends, where the plate begins.
        let nameBottom: CGFloat
        let plateTop: CGFloat
        /// The height that the icons of the bar reach at their largest.
        let iconsTop: CGFloat
    }
    /// "finalement fais qu'une barre sur ecran accueil comme l'autre,
    /// extensible en bas, mais garde cette taille pour la page accueil, et
    /// plus haut au meme niveau qu'actuel tu affiche les titres, ça fera de
    /// la place" (David, 27/11). One bar at the foot of the screen, as under
    /// the other screens, at the size of the home screen. The name stays
    /// where it stood above the bar in the middle of the 0.9.7, and the
    /// folders open in the room between them.
    func homeLayout(_ plan: DockPlan, size: CGSize) -> HomeLayout {
        let row = plan.arrangement
        // At the scale of one, how much higher the name stands above the loupe.
        let share = max(0.01, Desk.scale)
        let rise = FluxDockMetrics(hero: share).heroNameRise(zoom: dockZoom) / share
        let scale = FluxDockMetrics.heroScale(count: row.entries.count, breaks: row.breaks.count,
                                              width: size.width, height: size.height, rise: rise)
        let metrics = FluxDockMetrics(hero: scale)
        // The bar keeps above its plate the room where its icons grow.
        let growth = metrics.growth
        let plate = metrics.cell.height + metrics.platePadding * 2
        // The top of that bar in the middle of the 0.9.7, half its rise lower,
        // and at the foot of the screen now; a short window keeps the name
        // right above the bar.
        let middle = (size.height - growth - plate) / 2 + (metrics.heroNameRise(zoom: dockZoom) - growth) / 2
        let foot = size.height - FluxDockMetrics.edgeMargin - plate - growth
        return HomeLayout(scale: scale, metrics: metrics, nameBottom: min(middle, foot) + metrics.heroNameBottom(zoom: dockZoom),
                          plateTop: foot + growth, iconsTop: foot + metrics.heroNameBottom(zoom: dockZoom))
    }
    /// Height of the name of the application and of the time, at the top.
    static var homeBarHeight: CGFloat { Desk.pt(58) }

    var deskHome: some View {
        GeometryReader { geometry in
            let plan = dockPlan(hero: true)
            let layout = homeLayout(plan, size: geometry.size)
            let scale = layout.scale
            let headline = homeHeadline(plan)
            let fan = dockFanModel(plan)
            // "page d'accueil fais mieux que ça" (David, 3/12): above the
            // bar stands what the selected icon leads to, and not its name
            // alone in an empty room.
            let place = homeShelfPlace(layout, size: geometry.size)
            ZStack {
                if dockFan != nil { dockFanVeil }
                if let place { homeShelfScreen(place, plan: plan) }
                // The name of what is selected, where it stood.
                if place == nil {
                    Color.clear
                        .overlay(alignment: .top) {
                            ZStack {
                                VStack(spacing: 8 * scale) {
                                    Text(headline.title)
                                        .font(.system(size: 72 * scale, weight: .bold)).tracking(-1.6 * scale)
                                        .minimumScaleFactor(0.45)
                                        .accessibilityAddTraits(.isHeader)
                                    Text(headline.line)
                                        .font(.system(size: 23 * scale, weight: .medium)).foregroundStyle(.white.opacity(0.88))
                                        // The count is what the load is about to give.
                                        .opacity(library.isLoading ? 0 : 1)
                                }
                                // A long title of series shrinks before it leaves the window.
                                .lineLimit(1).frame(width: max(200, geometry.size.width - 96))
                                .shadow(color: .black.opacity(0.6), radius: Desk.pt(16), y: 4)
                                .id(headline.id).transition(.opacity)
                            }
                            // An open folder rises where the name stands.
                            .opacity(dockFan == nil ? 1 : 0)
                            .animation(stillMotion ? nil : .easeOut(duration: 0.2), value: headline.id)
                            .alignmentGuide(.top) { $0[.bottom] - layout.nameBottom }
                        }
                        .allowsHitTesting(false)
                        .transition(.opacity)
                }
                // Asked of its provider, the list has its panel (`ListLoadingPanel`);
                // the one kept on the device opens behind this window.
                if library.isLoading, library.synchronization == nil {
                    // "il fait une barre de progress de chargement de la liste
                    // au milieu de l'écran et puis il reste sur accueil", "barre
                    // dans le theme et couleurs choisies" (David, 1/12). In the
                    // middle of the screen, between the name and the bar of the
                    // icons and over neither; an open folder takes its place.
                    let room = 76 * scale
                    homeListProgress(scale: scale)
                        .position(x: geometry.size.width / 2,
                                  y: max(layout.nameBottom + room, min(geometry.size.height / 2, layout.plateTop - room)))
                        .opacity(dockFan == nil ? 1 : 0)
                        .allowsHitTesting(false)
                }
                // The bar, at the foot of the screen.
                dockItself(plan, fan: fan, hero: scale)
                    #if os(tvOS)
                    .focusSection()
                    #endif
                    .padding(.bottom, FluxDockMetrics.edgeMargin)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
                homeBar.frame(maxHeight: .infinity, alignment: .top)
                #if os(tvOS) && FLUX_CATALOG_UI_TESTING
                // The screen whose pictures stand behind, for a flow.
                Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
                    .accessibilityElement().accessibilityLabel("Fond montré")
                    .accessibilityIdentifier("flux-home-backdrop")
                    .accessibilityValue(shownSpace.rawValue)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                // The channel whose picture plays in its tile.
                LiveTVPreviewObserver(preview: livePreview) { preview in
                    Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
                        .accessibilityElement().accessibilityLabel("État de l’aperçu")
                        .accessibilityIdentifier("flux-home-preview")
                        .accessibilityValue("\(preview.previewedItemID ?? "none") \(String(describing: preview.phase))")
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                }
                #endif
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .animation(stillMotion ? nil : .easeOut(duration: 0.3), value: place == nil)
            .onAppear { homeSize = geometry.size }
            .onChange(of: geometry.size) { _, size in homeSize = size }
        }
        .onChange(of: homeItem) { _, item in
            if let kind = item.mediaKind { homeKind = kind }
        }
        // Back from a title, they were made on the way, to know where the remote goes.
        .onChange(of: homeContents, initial: true) { _, contents in if screens.shelves != contents { refreshHomeShelves() } }
        .accessibilityElement(children: .contain).accessibilityLabel("Accueil")
        .accessibilityIdentifier("desk-home-screen")
    }

    /// The programmes of the channels shown in large; not those of every list
    /// of favourites at once.
    private var homeWantsGuide: Bool {
        let place = shownPlace
        guard !library.isLoading, place.destination == nil || place == .destination(.live), let shelf = homeShelves.shelves[place] else { return false }
        return shelf.groups.contains { $0.shape == .screen }
    }

    private var homeLiveGuideChannels: [IPTVItem] {
        guard let shelf = homeShelves.shelves[shownPlace] else { return [] }
        var channels: [IPTVItem] = []
        if let selected = homeSelectedTile?.item, selected.kind == .live {
            channels.append(selected)
        }
        for group in shelf.groups {
            for tile in group.tiles {
                if let item = tile.item, item.kind == .live {
                    channels.append(item)
                }
            }
        }
        return channels
    }

    private var homeGuideKey: String {
        guard homeWantsGuide else { return "" }
        let ids = homeLiveGuideChannels.prefix(16).map(\.id).joined(separator: ",")
        return "\(library.selectedSourceID?.uuidString ?? "")|\(ids)"
    }

    /// Where the shelf of the selected destination stands; nil while the list
    /// is on its way, where it has nothing to show, or in a short window: the
    /// name then stands alone above the bar.
    private func homeShelfPlace(_ layout: HomeLayout, size: CGSize) -> HomeShelfPlace? {
        let unit = Desk.tv(1)
        let place = library.isLoading || homeShelves.shelves[shownPlace] == nil ? nil
            : HomeShelfPlace(size: size, top: Self.homeBarHeight, foot: layout.iconsTop, unit: unit, margin: Desk.tv(42))
        homeMemory.shown = place != nil && dockFan == nil
        if let place { homeMemory.screenRows = place.metrics.screenRows }
        return place
    }

    /// What is selected and what is known of it, and the shelf under it. An
    /// open folder of the bar rises in their place.
    private func homeShelfScreen(_ place: HomeShelfPlace, plan: DockPlan) -> some View {
        ZStack(alignment: .topLeading) {
            homeShade
            FluxBrowseReader(selection: browse) {
                GuideProgressReader(progress: library.guideProgress) {
                    let headline = homeHeadline(plan)
                    HomeHeadlineView(headline: headline, stage: selectionStage, unit: place.metrics.unit, loading: library.isLoading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .id(headline.id).transition(.opacity)
                        .animation(stillMotion ? nil : .easeOut(duration: 0.2), value: headline.id)
                }
            }
            .padding(.horizontal, place.metrics.margin)
            .frame(height: place.headlineHeight, alignment: .bottomLeading)
            .padding(.top, place.headlineTop)
            .allowsHitTesting(false)
            ZStack(alignment: .topLeading) {
                ForEach(homeVisited.contains(shownPlace) ? homeVisited : homeVisited + [shownPlace], id: \.self) { one in
                    if let shelf = homeShelves.shelves[one] {
                        GuideProgressReader(progress: library.guideProgress) { homeShelf(one, shelf: shelf, metrics: place.metrics) }
                    }
                }
            }
            .animation(stillMotion ? nil : .easeOut(duration: 0.22), value: shownPlace)
            .padding(.top, place.shelfTop)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .opacity(dockFan == nil ? 1 : 0)
        .allowsHitTesting(dockFan == nil)
        #if os(tvOS)
        .disabled(dockFan != nil)
        #endif
        .transition(.opacity)
        .deskBoxed()
    }

    /// The name and the shelf read over any picture: it darkens under them.
    private var homeShade: some View {
        LinearGradient(stops: [.init(color: .black.opacity(0.66), location: 0), .init(color: .black.opacity(0.34), location: 0.5),
                               .init(color: .black.opacity(0.10), location: 1)], startPoint: .leading, endPoint: .trailing)
            .ignoresSafeArea().allowsHitTesting(false).accessibilityHidden(true)
    }

    /// What a shelf is drawn from.
    private struct HomeShelfKey: Equatable {
        let shelf: HomeShelf
        let metrics: HomeShelfMetrics
        let active: Bool
        /// Selected with the keyboard; a television shows its own focus.
        let selected: String?
        let favorites: Set<String>
        let theme: VideoClubTheme
        let guideRevision: Int
    }

    private func homeShelf(_ place: HomePlace, shelf: HomeShelf, metrics: HomeShelfMetrics) -> some View {
        let active = place == shownPlace
        #if os(macOS)
        let selected = remoteNavigationActive ? HomeTileFocus(focusID)?.id : homeTileHover?.id
        #else
        let selected: String? = nil
        #endif
        let favorites = screens.favorites(on: shelf, at: place, in: library)
        let programmes = active && homeWantsGuide
        let key = HomeShelfKey(shelf: shelf, metrics: metrics, active: active, selected: active ? selected : nil,
                               favorites: favorites, theme: theme,
                               guideRevision: programmes ? library.guideRevision : 0)
        return FluxStable(key) {
            HomeShelfView(shelf: shelf, place: place, metrics: metrics, selected: key.selected, favorites: favorites, accent: themeAccent,
                          reduceMotion: reduceMotion, preview: livePreview, focus: nativeFocus, programme: { [library] item, date in library.currentProgramme(for: item, at: date) },
                          activate: { tile in pointerSelect(HomeTileFocus(place, tile.id).id); openHomeTile(tile) },
                          hold: { tile in chooseFavoritesAtHome(tile) },
                          hover: { tile, inside in hoverHomeTile(tile, of: place, inside: inside) })
                .opacity(key.active ? 1 : 0)
                .allowsHitTesting(key.active)
                .accessibilityHidden(!key.active)
                #if os(tvOS)
                .disabled(!key.active)
                #endif
        }.equatable()
    }

    private func hoverHomeTile(_ tile: HomeTile, of place: HomePlace, inside: Bool) {
        #if os(macOS)
        guard place == shownPlace else { return }
        let target = HomeTileFocus(place, tile.id)
        if inside {
            if remoteNavigationActive { remoteNavigationActive = false }
            if homeTileHover != target { homeTileHover = target }
        } else if homeTileHover == target {
            homeTileHover = nil
        }
        #endif
    }
    /// The lists of a title of the shelf: the remote stays on its tile.
    private func chooseFavoritesAtHome(_ tile: HomeTile) {
        itemDockExtra = nil
        itemHomeTile = tile
        itemOptions = tile.item
    }

    /// The list kept on the device is opening, in a window of the theme in
    /// the middle of the home screen: the application opens on the home
    /// screen at once, stays there, and its list arrives behind.
    private func homeListProgress(scale: CGFloat) -> some View {
        HStack(spacing: 16 * scale) {
            ProgressView()
                #if os(macOS)
                .controlSize(.small)
                #else
                .scaleEffect(0.5)
                #endif
                .frame(width: 26 * scale, height: 26 * scale)
            Text(InterfaceLanguage.text("Chargement de la liste…")).font(.system(size: 28 * scale, weight: .semibold))
        }
        .padding(.horizontal, 34 * scale).padding(.vertical, 26 * scale)
        .fluxWindow(radius: 24 * scale)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(InterfaceLanguage.text("Chargement de la liste…"))
        .accessibilityIdentifier("home-playlist-progress")
    }

    /// Name of the application and of its source, then the date and the time.
    private var homeBar: some View {
        HStack(alignment: .firstTextBaseline, spacing: Desk.tv(16)) {
            Text(verbatim: "DOCK IPTV").font(Desk.font(.headline, .heavy)).tracking(Desk.tv(2.4))
            if let source = library.selectedSource {
                Rectangle().fill(.white.opacity(0.39)).frame(width: 1, height: Desk.tv(16))
                    .accessibilityHidden(true)
                Text(source.name).font(Desk.font(.callout, .medium)).lineLimit(1).truncationMode(.tail)
                    .foregroundStyle(.white.opacity(0.83))
            }
            Spacer(minLength: Desk.tv(14))
            TimelineView(.everyMinute) { context in
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: Desk.tv(13)) {
                        Text(context.date.formatted(.dateTime.weekday(.wide).day().month(.wide)))
                            .foregroundStyle(.white.opacity(0.78))
                        Text(context.date.formatted(.dateTime.hour().minute())).bold().monospacedDigit()
                    }.fixedSize()
                    Text(context.date.formatted(.dateTime.hour().minute())).bold().monospacedDigit()
                }
                .font(Desk.font(.callout, .medium))
            }.layoutPriority(1)
        }
        .foregroundStyle(.white)
        .padding(.horizontal, Desk.tv(42)).padding(.top, Desk.tv(22))
        .frame(height: Self.homeBarHeight, alignment: .top)
        .background(LinearGradient(colors: [.black.opacity(0.54), .clear], startPoint: .top, endPoint: .bottom))

    }
}
#endif

#if os(macOS) || os(tvOS)
// MARK: - Desk screens (Mac): navigation column, channels, preview, catalogue

extension FluxScreen {
    // MARK: Navigation column

    /// The same column in every section: scopes and categories, the countries
    /// of the channels, or the favourite lists of the three kinds.
    private var deskSidebar: some View {
        return VStack(alignment: .leading, spacing: Desk.tv(10)) {
            if library.searchScreen { searchSidebar }
            else if favoritesMode { favoritesSidebar }
            else if sidebarCountries && facetAvailable { countriesSidebar }
            else { scopeSidebar }
        }
        .padding(Desk.tv(13)).frame(width: liveSidebarWidth)
        .frame(maxHeight: .infinity, alignment: .top)
        // A frame drawn after the glass would be sampled by it: the frames
        // of the zones belong to what each glass panel shows.
        .overlay { zoneFrame(.column, radius: Desk.pt(25)) }
        .fluxWindow(radius: Desk.pt(25))
        .accessibilityElement(children: .contain)
        .contentShape(.accessibility, Rectangle())
        .accessibilityIdentifier("desk-sidebar")
    }

    /// Back and the home screen are at the top of every navigation column,
    /// and the key that folds the column of a section away (0.9.12). With
    /// the search, the reload and the pages they form the top zone.
    private func sidebarHeading(_ title: String) -> some View {
        DeskColumnHeader(title: title, backTitle: deskBackTitle,
                         back: { deskLeaveScreen() }, home: { showHome() }, holdBack: { holdBack() },
                         fold: columnFoldable ? { setDeskPanel(.column, folded: true) } : nil,
                         focusedID: focusShown ? shownFocusID : nil, systemFocus: nativeFocus)
            .overlay { zoneFrame(.top, radius: Desk.pt(14), outset: 6, labelled: false) }
    }

    /// A panel folded away: a strip along its edge, with the key that
    /// unfolds it. Back and Home move into the adjoining header.
    private func deskRail(_ panel: DeskPanel) -> some View {
        let shown = focusShown ? shownFocusID : nil
        return VStack(spacing: Desk.pt(12)) {
            DeskHeaderButton(symbol: panel.symbol, title: panel.unfoldTitle, identifier: panel.unfoldID,
                             focused: shown == panel.unfoldID) { setDeskPanel(panel, folded: false) }
                .fluxFocus(nativeFocus, id: panel.unfoldID).id(panel.unfoldID)
            // What is folded there: the name the column bears.
            DeskRailCaption(title: library.contentKind == .live ? InterfaceLanguage.text("TÉLÉVISION") : library.contentKind == .movie ? InterfaceLanguage.text("FILMS") : InterfaceLanguage.text("SÉRIES"),
                            leading: true)
                .padding(.top, Desk.pt(4))
            Spacer(minLength: 0)
        }
        .padding(.vertical, Desk.pt(14))
        .frame(width: deskRailWidth)
        .frame(maxHeight: .infinity, alignment: .top)
        #if os(macOS)
        // The pointer unfolds the panel from anywhere on its strip.
        .contentShape(Rectangle())
        .onTapGesture { setDeskPanel(panel, folded: false) }
        #endif
        .overlay { zoneFrame(.column, radius: Desk.pt(25)) }
        .fluxWindow(radius: Desk.pt(25))
        .accessibilityElement(children: .contain)
    }

    @ViewBuilder private var scopeSidebar: some View {
        let kind = library.contentKind
        sidebarHeading(kind == .live ? InterfaceLanguage.text("TÉLÉVISION") : kind == .movie ? InterfaceLanguage.text("FILMS") : InterfaceLanguage.text("SÉRIES"))
        // The filter of the categories above the countries, on every
        // screen: "filtre au-dessus de langue", then "fais pareil partout
        // toutes versions" (David, 2/12). The list and the countries are
        // next to each other, and no field of text stands between them.
        #if os(tvOS)
        // The field of the television opens its own keyboard. As fine as a
        // row of the column since the 0.9.18 (`LiveTVScopeLabel.font`).
        HStack(spacing: Desk.tv(8)) {
            Image(systemName: "magnifyingglass").font(LiveTVScopeLabel.font(18, .callout)).foregroundStyle(DeskColumnInk.function)
            TextField("Filtrer les catégories", text: $library.groupSearch,
                      prompt: Text("Filtrer les catégories").font(LiveTVScopeLabel.font(19, .callout))
                        .foregroundStyle(liveGroupSearchFocus ? Color.black.opacity(0.55) : DeskColumnInk.function.opacity(0.85)))
                .textFieldStyle(.plain).font(LiveTVScopeLabel.font(19, .callout))
                .frame(height: Self.fineFieldHeight)
                .focused($liveGroupSearchFocus)
                .onSubmit {
                    enterColumn(on: liveGroups.first.map { "live-category-\($0)" } ?? "group-all")
                }
        }
        .padding(.leading, Desk.tv(12)).padding(.trailing, Desk.tv(4)).padding(.vertical, Desk.tv(3))
        // Empty, the field shows a platter of the system taller than the
        // fine field: it stays inside it, as in the search field.
        .clipShape(RoundedRectangle(cornerRadius: Desk.tv(14)))
        .fluxWindow(radius: Desk.tv(14))
        .overlay {
            RoundedRectangle(cornerRadius: Desk.tv(14))
                .strokeBorder(.selectionFrame.opacity(liveGroupSearchFocus ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false)
        }
        #else
        HStack(spacing: Desk.tv(8)) {
            Image(systemName: "magnifyingglass").foregroundStyle(DeskColumnInk.function)
            TextField("Filtrer les catégories", text: $library.groupSearch,
                      prompt: Text("Filtrer les catégories").foregroundStyle(DeskColumnInk.function.opacity(0.85)))
                .textFieldStyle(.plain)
                .focused($liveGroupSearchFocus)
                .onSubmit {
                    liveGroupSearchFocus = false
                    focusID = liveGroups.first.map { "live-category-\($0)" } ?? "group-all"
                    systemFocus = focusID
                }
            if !groupSearch.isEmpty {
                Button { groupSearch = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary) }
                    .buttonStyle(.plain).accessibilityLabel("Effacer la recherche de catégories")
            }
        }
        .font(LiveTVScopeLabel.font(19, .callout)).padding(.horizontal, Desk.tv(12))
        .frame(minHeight: Self.fineFieldHeight + 2 * Desk.tv(3))
        .fluxWindow(radius: Desk.tv(14))
        #endif
        if facetAvailable { liveCountryButton }
        ScrollViewReader { reader in
            let _ = (scrolls.column = reader)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: Desk.tv(4)) {
                    liveScopeButton(kind == .live ? "Toutes les chaînes" : kind == .movie ? "Tous les films" : "Toutes les séries",
                                    symbol: "square.grid.2x2", id: "group-all",
                                    count: library.scopeCount(), family: .function) { showAllCatalog() }
                    if kind == .live {
                        liveGuideButton
                    }
                    ForEach(library.currentPresets) { preset in
                        liveScopeButton(preset.name, symbol: preset.symbol,
                                        id: "live-preset-\(preset.id)", count: library.favoriteCount(preset),
                                        family: .function, starred: preset.isDefault) {
                            selectLivePreset(preset.id)
                        }
                    }
                    if kind == .movie {
                        liveScopeButton("À reprendre", symbol: "clock.arrow.circlepath", id: "continue-only", family: .function) { toggleResumeFilter() }
                    }
                    liveScopeButton("Gérer les listes", symbol: "slider.horizontal.3", id: "live-manage-lists", family: .function) { presentLists() }
                    // The categories of the provider, or the groups of a fact
                    // of the titles (Réglages › Bibliothèque, 15/12).
                    sidebarSectionTitle(library.scopeGrouping.heading)
                    ForEach(liveGroups, id: \.self) { name in
                        liveScopeButton(library.groupTitle(name), symbol: library.scopeGrouping.symbol, id: "live-category-\(name)",
                                        count: library.scopeCount(group: name)) { toggleCategory(name) }
                    }
                    if liveGroups.isEmpty {
                        Text(groupSearch.isEmpty ? "Les catégories apparaîtront avec votre catalogue." : "Aucune catégorie correspondante.")
                            .font(Desk.font(.caption)).foregroundStyle(.secondary).padding(Desk.pt(12))
                    }
                }.padding(.vertical, Desk.pt(3)).fluxPointerList()
            }
            .onChange(of: focusChange) { _, change in
                if let id = change.id, remoteNavigationActive, isDeskSidebarID(id) { centreColumn(on: id) }
            }
        }
    }

    /// OK keeps the chosen category and enters its grid, including on the active row.
    private func toggleCategory(_ name: String) {
        library.selectedPresetID = nil
        if group == name { return }
        if library.contentKind == .live {
            selectLiveGroup(name)
        } else {
            // "À reprendre" keeps combining with a category for films.
            group = name
            liveGroupSearchFocus = false
            clearPreview(); resetCatalogWindow()
        }
    }

    private func flag(_ code: String?) -> String {
        guard let code else { return "🌍" }
        let letters = code.uppercased().unicodeScalars
        guard code != LiveCountry.unknownCode, letters.count == 2, letters.allSatisfy({ (65...90).contains($0.value) }) else { return "🏳️" }
        return String(String.UnicodeScalarView(letters.compactMap { UnicodeScalar(0x1F1E6 + $0.value - 65) }))
    }

    @ViewBuilder private var countriesSidebar: some View {
        let entries = facetEntries
        let live = library.contentKind == .live
        HStack(spacing: Desk.tv(10)) {
            DeskHeaderButton(symbol: "chevron.left", title: InterfaceLanguage.text("Revenir aux catégories"),
                             identifier: "countries-back", focused: selectedByKeyboard("countries-back")) {
                pointerSelect("countries"); closeCountries()
            }.fluxFocus(nativeFocus, id: "countries-back").id("countries-back")
            Text(live ? "Pays" : "Langue")
                .font(LiveTVScopeLabel.font(29, .title2, .bold)).lineLimit(1).minimumScaleFactor(0.8)
                .accessibilityAddTraits(.isHeader)
            Spacer(minLength: 0)
            DeskHeaderButton(symbol: "magnifyingglass", title: InterfaceLanguage.text(live ? "Rechercher un pays" : "Rechercher une langue"),
                             identifier: "countries-find", focused: selectedByKeyboard("countries-find")) {
                pointerSelect("countries-find"); showingCountries = true
            }.fluxFocus(nativeFocus, id: "countries-find").id("countries-find")
        }.padding(.horizontal, Desk.tv(4)).padding(.top, Desk.tv(4))
        Text("Sélection multiple")
            .font(LiveTVScopeLabel.font(17, .caption, .medium))
            .foregroundStyle(.secondary).padding(.horizontal, Desk.tv(9))
        ScrollViewReader { reader in
            let _ = (scrolls.column = reader)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: Desk.tv(3)) {
                    countryRow(code: nil, name: InterfaceLanguage.text(live ? "Tous les pays" : "Toutes les langues"),
                               count: entries.reduce(0) { $0 + $1.count })
                    Divider().padding(.horizontal, Desk.tv(10)).padding(.vertical, Desk.tv(5))
                    ForEach(entries, id: \.code) { entry in
                        countryRow(code: entry.code, name: entry.name, count: entry.count)
                    }
                }.padding(.vertical, Desk.pt(3)).fluxPointerList()
            }
            .onAppear { reader.scrollTo(library.countryCode ?? "country-all", anchor: .center) }
            .onChange(of: focusChange) { _, change in
                if let id = change.id, remoteNavigationActive, isDeskSidebarID(id) { centreColumn(on: id) }
            }
        }
    }

    private func countryRow(code: String?, name: String, count: Int) -> some View {
        let id = code.map { "country-\($0)" } ?? "country-all"
        let selected = code.map(library.countryCodes.contains) ?? library.countryCodes.isEmpty
        let key = CountryKey(code: code, name: name, count: count, selected: selected, keyboard: selectedByKeyboard(id),
                             live: library.contentKind == .live, theme: theme)
        return FluxStable(key) { countryRowBody(code: code, name: name, count: count, id: id, key: key) }.equatable()
    }

    /// What a row of the countries or of the languages is drawn from.
    private struct CountryKey: Equatable {
        let code: String?
        let name: String
        let count: Int
        let selected: Bool
        let keyboard: Bool
        let live: Bool
        let theme: VideoClubTheme
    }

    private func countryRowBody(code: String?, name: String, count: Int, id: String, key: CountryKey) -> some View {
        let selected = key.selected
        return Button { pointerSelect(id); selectLiveCountry(code) } label: {
          FluxFocused(id: id, logical: key.keyboard) { focused in
            let ink = FluxSelection.ink(focused, otherwise: Color.white)
            HStack(spacing: Desk.tv(9)) {
                Group {
                    if code == nil {
                        Image(systemName: key.live ? "globe" : "character.bubble")
                            .font(LiveTVScopeLabel.font(23, .title3, .medium))
                    } else if key.live && code != LiveCountry.unknownCode {
                        Text(flag(code)).font(LiveTVScopeLabel.font(25, .title3))
                    } else if key.live {
                        Image(systemName: "questionmark.circle").font(LiveTVScopeLabel.font(22, .title3))
                    } else if let code {
                        Text(code == MediaLanguage.unknownCode ? "?" : code.uppercased())
                            .font(LiveTVScopeLabel.font(13, .caption2, .bold)).minimumScaleFactor(0.65)
                            .padding(.horizontal, Desk.tv(3)).frame(minHeight: Desk.tv(21))
                            .background(ink.opacity(0.12), in: RoundedRectangle(cornerRadius: Desk.tv(4)))
                    }
                }.frame(width: Desk.tv(34)).accessibilityHidden(true)
                Text(name).font(LiveTVScopeLabel.font(21, .callout, selected || focused ? .semibold : .regular))
                    .lineLimit(2).frame(maxWidth: .infinity, alignment: .leading)
                Text(count, format: .number)
                    .font(LiveTVScopeLabel.font(17, .caption, .medium).monospacedDigit())
                    .foregroundStyle(ink.opacity(focused ? 0.72 : 0.76))
                Image(systemName: "checkmark.circle.fill")
                    .font(LiveTVScopeLabel.font(18, .callout, .semibold))
                    .foregroundStyle(ink).opacity(selected ? 1 : 0)
                    .accessibilityHidden(true)
            }
            .foregroundStyle(ink)
            .padding(.horizontal, Desk.tv(11)).padding(.vertical, Desk.tv(10))
            .frame(minHeight: Desk.tv(49))
            .background(FluxSelection.fill(focused, otherwise: selected ? themeAccent.opacity(0.29) : .clear),
                        in: RoundedRectangle(cornerRadius: Desk.tv(13), style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: Desk.tv(13)))
          }
        }
        // The focus binding belongs to the button itself: nothing may stand
        // between them, or the remote cannot be sent to the row.
        .buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: id, quiet: true).id(id)
        .accessibilityIdentifier("live-country-option-\(code ?? "all")")
        .accessibilityLabel(name)
        .accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityValue("\(count) \(library.contentKind == .live ? "chaînes" : "titres")\(selected ? ", sélectionné" : "")")
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "live-country-option-\(code ?? "all")").allowsHitTesting(false))
        #endif
    }

    @ViewBuilder private var favoritesSidebar: some View {
        sidebarHeading(InterfaceLanguage.text("FAVORIS"))
        ScrollViewReader { reader in
            let _ = (scrolls.column = reader)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: Desk.tv(4)) {
                    ForEach(IPTVMediaKind.allCases, id: \.self) { kind in
                        sidebarSectionTitle(kind.frenchTitle.uppercased(), first: kind == .live)
                        ForEach(library.presets.lists(for: kind)) { preset in
                            liveScopeButton(preset.name, symbol: preset.isDefault ? "star.fill" : "text.badge.star",
                                            id: "favorite-list-\(preset.id)", count: library.favoriteCount(preset),
                                            starred: preset.isDefault) { selectFavoriteList(preset) }
                        }
                        newListRow(kind)
                        // The libraries that fill themselves.
                        ForEach(library.autoLists.filter { $0.kind == kind }) { list in
                            liveScopeButton(list.name, symbol: list.symbol, id: "favorite-list-\(list.id)", count: library.favoriteCount(list),
                                            identified: true) { selectFavoriteList(list) }
                        }
                        // What the dock keeps of this kind, section by section.
                        // A section may keep titles of several kinds: its
                        // row is named by the kind as well, here and for the focus.
                        ForEach(favoriteShelves(kind).map { (id: favoriteShelfID(kind, $0.section.id) ?? "", shelf: $0) }, id: \.id) { row in
                            liveScopeButton("Dock · " + library.visibleDockShelf.path(to: row.shelf.section.id).map(\.name).joined(separator: " › "),
                                            symbol: row.shelf.section.isFolder ? (row.shelf.section.symbol ?? "folder.fill") : "dock.rectangle",
                                            id: row.id, count: row.shelf.count, identified: true) {
                                selectFavoriteShelf(row.shelf.section, kind: kind)
                            }
                        }
                    }
                }.padding(.vertical, Desk.pt(3)).fluxPointerList()
            }
            .onChange(of: focusChange) { _, change in
                if let id = change.id, remoteNavigationActive, isDeskSidebarID(id) { centreColumn(on: id) }
            }
        }
    }

    /// The column of the search: where to look, with what the query finds
    /// in each kind, and the last queries sent.
    @ViewBuilder private var searchSidebar: some View {
        sidebarHeading("RECHERCHE")
        ScrollViewReader { reader in
            let _ = (scrolls.column = reader)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: Desk.tv(4)) {
                    sidebarSectionTitle("CHERCHER DANS", first: true)
                    ForEach(IPTVMediaKind.allCases, id: \.self) { kind in
                        liveScopeButton(Self.searchKindTitle(kind), symbol: FluxDockItem(kind: kind).symbol,
                                        id: Self.searchKindID(kind),
                                        count: searchQuery.isEmpty ? nil : library.searchCounts[kind],
                                        identified: true, family: .function) { searchIn(kind) }
                    }
                    if !library.recentSearches.isEmpty {
                        sidebarSectionTitle("RECHERCHES RÉCENTES")
                        ForEach(Array(library.recentSearches.enumerated()), id: \.offset) { index, query in
                            liveScopeButton(query, symbol: "clock.arrow.circlepath", id: "\(Self.searchRecentPrefix)\(index)",
                                            identified: true) {
                                searchAgain(query)
                            }
                        }
                    }
                    if !library.search.isEmpty {
                        liveScopeButton("Effacer la recherche", symbol: "xmark.circle", id: Self.searchClearID,
                                        identified: true, family: .function) { clearSearch() }
                            .padding(.top, Desk.pt(10))
                    }
                }.padding(.vertical, Desk.pt(3)).fluxPointerList()
            }
            .onChange(of: focusChange) { _, change in
                if let id = change.id, remoteNavigationActive, isDeskSidebarID(id) { centreColumn(on: id) }
            }
        }
    }
    static func searchKindTitle(_ kind: IPTVMediaKind) -> String {
        switch kind {
        case .live: "Chaînes"
        case .movie: "Films"
        case .series: "Séries"
        }
    }
    static func searchKindID(_ kind: IPTVMediaKind) -> String { "search-kind-\(kind.rawValue)" }
    static let searchRecentPrefix = "search-recent-"
    static let searchClearID = "search-clear"
    private var searchSidebarIDs: [String] {
        IPTVMediaKind.allCases.map { Self.searchKindID($0) }
            + library.recentSearches.indices.map { "\(Self.searchRecentPrefix)\($0)" }
            + (library.search.isEmpty ? [] : [Self.searchClearID])
    }

    /// The search looks among the titles of another kind; the query stays.
    private func searchIn(_ kind: IPTVMediaKind) {
        guard library.searchScreen, library.contentKind != kind else { return }
        changeKind(kind)
    }
    /// A query kept among the last ones runs again, and the remote goes to
    /// what it finds.
    private func searchAgain(_ query: String) {
        guard library.searchScreen else { return }
        library.search = query
        library.rememberSearch()
        searchFocus = false
        focusFirstItem()
    }
    /// The query goes; the remote goes back to the field, for another one.
    private func clearSearch() {
        library.applyAdvanced(CatalogQuery(), languages: [])
        search()
    }

    /// What the screen of the search shows when it finds nothing, or
    /// before anything is typed.
    private var searchEmptyState: some View {
        let noun: String
        switch library.contentKind {
        case .live: noun = InterfaceLanguage.text("les chaînes")
        case .movie: noun = InterfaceLanguage.text("les films")
        case .series: noun = InterfaceLanguage.text("les séries")
        }
        return VStack(spacing: Desk.pt(16)) {
            Image(systemName: "magnifyingglass").font(Desk.system(48, .light)).foregroundStyle(themeAccent)
            Text(searchQuery.isEmpty ? "Que cherchez-vous ?" : "Rien pour « \(searchQuery) » dans \(noun)")
                .font(Desk.font(.title3, .semibold)).multilineTextAlignment(.center).lineLimit(2)
            Text(searchQuery.isEmpty ? "Saisissez dans le champ le nom d’une chaîne, d’un film ou d’une série."
                 : "Essayez un autre mot, ou cherchez ailleurs depuis la colonne.")
                .font(Desk.font(.callout)).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }.padding(Desk.pt(24)).frame(maxWidth: .infinity, maxHeight: .infinity)
        .accessibilityElement(children: .combine).accessibilityIdentifier("search-empty-state")
    }

    private var listNameField: some View {
        TextField("Nom de la liste", text: $newListName)
            .textFieldStyle(.plain).focused($listNameFocus)
            .background(DeskFocusReport { if $0 { listNameRequested = false } })
            .onChange(of: newListName) { _, _ in
                if listNameRequested { listNameRequested = false }
            }
            .task {
                for _ in 0..<12 {
                    guard !Task.isCancelled, listNameRequested, !modalOpen, page == .catalogue,
                          favoritesMode, newListKind != nil || renamingList else { return }
                    #if os(macOS)
                    if listNameFocus, hostWindow.window?.firstResponder is NSText { listNameRequested = false; return }
                    #endif
                    if listNameFocus { listNameFocus = false }
                    await Task.yield()
                    guard !Task.isCancelled, listNameRequested, !modalOpen, page == .catalogue,
                          favoritesMode, newListKind != nil || renamingList else { return }
                    listNameFocus = true
                    do { try await Task.sleep(for: .milliseconds(100)) } catch { return }
                }
                if listNameRequested { listNameRequested = false; listNameFocus = false }
            }
    }

    @ViewBuilder private func newListRow(_ kind: IPTVMediaKind) -> some View {
        if newListKind == kind {
            VStack(alignment: .leading, spacing: Desk.pt(5)) {
                HStack(spacing: Desk.pt(7)) {
                    listNameField
                        .onSubmit { commitNewList(kind) }
                        .onExitCommand { newListKind = nil }
                    Button { commitNewList(kind) } label: { Image(systemName: "checkmark.circle.fill").foregroundStyle(themeAccent) }
                        .buttonStyle(.plain).accessibilityLabel("Créer la liste")
                        .disabled(newListName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    Button { newListKind = nil } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary) }
                        .buttonStyle(.plain).accessibilityLabel("Annuler la nouvelle liste")
                }
                .font(Desk.font(.callout)).padding(.horizontal, Desk.pt(12)).padding(.vertical, Desk.pt(10))
                .background(.black.opacity(0.22), in: RoundedRectangle(cornerRadius: Desk.pt(13)))
                if listNameInvalid {
                    Text("Nom déjà utilisé ou trop long.").font(Desk.font(.caption2)).foregroundStyle(.orange).padding(.horizontal, Desk.pt(12))
                }
            }
        } else {
            liveScopeButton("Nouvelle liste", symbol: "plus", id: "favorite-new-\(kind.rawValue)", family: .function) { beginNewList(kind) }
        }
    }

    func beginNewList(_ kind: IPTVMediaKind) {
        renamingList = false; confirmingListDeletion = false; listNameInvalid = false
        newListName = ""; newListKind = kind; listNameRequested = true
    }

    private func commitNewList(_ kind: IPTVMediaKind) {
        guard page == .catalogue, favoritesMode, newListKind == kind else { return }
        let before = Set(library.presets.lists(for: kind).map(\.id))
        guard library.createPreset(name: newListName, kind: kind) else { listNameInvalid = true; return }
        listNameInvalid = false; newListKind = nil
        if let created = library.presets.lists(for: kind).first(where: { !before.contains($0.id) }) { selectFavoriteList(created) }
    }

    /// The keys of the list of favourites on screen, in the order of the line:
    /// the arrows of a Mac went from the search past them.
    private var favoriteListKeys: [String] {
        guard favoritesMode, let preset = library.selectedPreset else { return [] }
        let own = Self.isOwnList(preset)
        if renamingList { return own ? ["favorite-rename-save", "favorite-rename-cancel"] : [] }
        if confirmingListDeletion { return own ? ["favorite-delete-cancel", "favorite-delete-confirm"] : [] }
        return (Self.entersDock(preset) ? ["favorite-dock"] : []) + (own ? ["favorite-rename", "favorite-delete"] : [])
    }
    /// A list that the user made: it has a name to change, and can go.
    private static func isOwnList(_ list: FavoritePreset) -> Bool { !list.isDefault && !list.isAutomatic }
    /// The dock always shows the lists of a rule, which are set with it.
    private static func entersDock(_ list: FavoritePreset) -> Bool { !list.isAutomatic || AutoShelf(listID: list.id) != nil }
    private func actOnFavoriteList(_ id: String) {
        guard page == .catalogue, favoriteListKeys.contains(id), let preset = library.selectedPreset else { return }
        switch id {
        case "favorite-dock": library.setDockStack(preset.id, shown: !library.displayDockShelf.showsStack(preset.id))
        case "favorite-rename":
            newListKind = nil
            listNameInvalid = false; newListName = preset.name; renamingList = true; listNameRequested = true
        case "favorite-rename-save": renameList(preset)
        case "favorite-rename-cancel": renamingList = false
        case "favorite-delete": newListKind = nil; confirmingListDeletion = true
        case "favorite-delete-cancel": confirmingListDeletion = false
        case "favorite-delete-confirm":
            let kind = preset.kind
            library.deletePreset(preset)
            confirmingListDeletion = false
            if let fallback = library.presets.lists(for: kind).first { selectFavoriteList(fallback) }
        default: break
        }
        #if os(tvOS)
        // Prefer Cancel when Delete is replaced by its confirmation.
        if !favoriteListKeys.contains(id), !renamingList, let next = favoriteListKeys.first {
            handDeskFocus(to: next)
        }
        #endif
    }

    /// A list created by the user can be renamed or removed from its own screen.
    @ViewBuilder private var favoriteListActions: some View {
        if favoritesMode, let preset = library.selectedPreset, Self.entersDock(preset), !renamingList, !confirmingListDeletion {
            // Any list can stand in the dock as a folder.
            let shown = library.displayDockShelf.showsStack(preset.id)
            navButton(shown ? "Retirer du dock" : "Dossier dans le dock", icon: "dock.rectangle", id: "favorite-dock", active: shown) { actOnFavoriteList("favorite-dock") }
        }
        if favoritesMode, let preset = library.selectedPreset, Self.isOwnList(preset) {
            if renamingList {
                listNameField
                    .onSubmit { renameList(preset) }
                    .onExitCommand { renamingList = false }
                    .padding(.horizontal, Desk.pt(12)).padding(.vertical, Desk.pt(9)).frame(width: Desk.pt(220))
                    .background(.black.opacity(0.25), in: RoundedRectangle(cornerRadius: Desk.pt(12)))
                    .overlay { RoundedRectangle(cornerRadius: Desk.pt(12)).strokeBorder(listNameInvalid ? Color.orange : .white.opacity(0.12), lineWidth: 1) }
                navButton("Enregistrer", icon: "checkmark", id: "favorite-rename-save") { actOnFavoriteList("favorite-rename-save") }
                navButton("Annuler", icon: "xmark", id: "favorite-rename-cancel", iconOnly: true) { actOnFavoriteList("favorite-rename-cancel") }
            } else if confirmingListDeletion {
                Text("Supprimer cette liste ?").font(Desk.font(.callout, .semibold))
                navButton("Annuler", icon: "xmark", id: "favorite-delete-cancel") { actOnFavoriteList("favorite-delete-cancel") }
                navButton("Supprimer", icon: "trash", id: "favorite-delete-confirm", active: true) { actOnFavoriteList("favorite-delete-confirm") }
            } else {
                navButton("Renommer", icon: "pencil", id: "favorite-rename") { actOnFavoriteList("favorite-rename") }
                navButton("Supprimer", icon: "trash", id: "favorite-delete", iconOnly: true) { actOnFavoriteList("favorite-delete") }
            }
        }
    }

    private func renameList(_ preset: FavoritePreset) {
        guard page == .catalogue, favoritesMode, renamingList, renameListID == preset.id else { return }
        if library.renamePreset(preset, name: newListName) { renamingList = false; listNameInvalid = false }
        else { listNameInvalid = true }
    }

    // MARK: Title and search shared by the three sections

    private var deskTitle: String {
        if library.searchScreen { return InterfaceLanguage.text("Recherche") }
        if continueOnly { return InterfaceLanguage.text("À reprendre") }
        if favoritesMode, let shown = library.favoriteDockSectionID, library.visibleDockShelf.section(id: shown) != nil {
            return InterfaceLanguage.format("Dock · %@", library.visibleDockShelf.path(to: shown).map(\.name).joined(separator: " › "))
        }
        if let preset = library.selectedPreset { return favoritesMode ? InterfaceLanguage.format("%@ · %@", preset.name, InterfaceLanguage.text(preset.kind.frenchTitle)) : preset.name }
        if let group { return library.groupTitle(group) }
        return library.contentKind == .live ? InterfaceLanguage.text("Télévision") : InterfaceLanguage.text(environment.title)
    }
    private var deskSubtitle: String {
        let count = visible.count
        let one: String
        let many: String
        switch library.contentKind {
        case .live: one = "chaîne"; many = "chaînes"
        case .movie: one = "film"; many = "films"
        case .series: one = "série"; many = "séries"
        }
        let amount = library.isFiltering ? InterfaceLanguage.text("Recherche…") : countLabel(count, one, many)
        let source = library.selectedSource?.name ?? InterfaceLanguage.text("Bibliothèque")
        // Before anything is typed, where the search will look.
        if library.searchScreen && searchQuery.isEmpty { return InterfaceLanguage.format("Dans les %@ · %@", InterfaceLanguage.text(Self.searchKindTitle(library.contentKind)).lowercased(), source) }
        // The count first: a long name of source is what a narrow line cuts.
        return InterfaceLanguage.format("%@ · %@", amount, source)
    }

    /// The name of what is shown and, where there is room, what it holds.
    private func deskTitleBlock(subtitle: Bool) -> some View {
        VStack(alignment: .leading, spacing: Desk.tv(3)) {
            Text(deskTitle).font(LiveTVScopeLabel.font(27, .title2, .bold)).lineLimit(1).minimumScaleFactor(0.75)
                .shadow(color: .black.opacity(0.5), radius: Desk.pt(6), y: 1)
            if subtitle {
                Text(deskSubtitle).font(LiveTVScopeLabel.font(17, .caption)).foregroundStyle(.secondary).lineLimit(1)
                    .shadow(color: .black.opacity(0.5), radius: Desk.pt(4), y: 1)
            }
        }
    }
    /// The axis switch replaces the expanding synopsis beside Refresh.
    @ViewBuilder private var deskTopActions: some View {
        favoriteListActions
        catalogAxisButton.fluxThemedNavigation(radius: Desk.tv(16))
        navButton("Actualiser", icon: "arrow.clockwise", id: "reload", iconOnly: true, compact: true) { library.reloadSelected() }
            .disabled(library.selectedSourceID == nil || library.isLoading)
            .fluxThemedNavigation(radius: Desk.tv(16))
    }
    /// The keys at the end of the line, at the width they ask for: the line
    /// is chosen by it, whichever arrangement shows them.
    private func deskTopActionRow(_ measured: @escaping (CGFloat) -> Void) -> some View {
        HStack(alignment: .center, spacing: Desk.pt(DeskTopBandFit.spacing)) { deskTopActions }
            .fixedSize()
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { measured($0) }
    }
    private func deskTitleRow(actions measured: @escaping (CGFloat) -> Void) -> some View {
        HStack(alignment: .center, spacing: Desk.pt(10)) {
            deskTitleBlock(subtitle: true)
            Spacer(minLength: 0)
            deskTopActionRow(measured)
        }.padding(.horizontal, Desk.pt(DeskTopBandFit.edge))
    }

    /// `short`: beside the title of a narrow column, which says what is searched.
    private func deskSearchField(short: Bool) -> some View {
        let prompt: String
        switch library.contentKind {
        case _ where short: prompt = InterfaceLanguage.text("Rechercher")
        case .live: prompt = InterfaceLanguage.text("Rechercher une chaîne")
        case .movie: prompt = InterfaceLanguage.text("Rechercher un film")
        case .series: prompt = InterfaceLanguage.text("Rechercher une série")
        }
        #if os(tvOS)
        // The field of the television opens its own keyboard; the glass
        // around it marks it on the decor and shows when the remote is on it.
        // Finer since the 0.9.18: 52 points high instead of 83.
        return HStack(spacing: Desk.tv(10)) {
            Image(systemName: "magnifyingglass").font(LiveTVScopeLabel.font(19, .body, .semibold))
                .foregroundStyle(searchFocus ? .primary : .secondary)
            // Under the remote the system draws the field light: its prompt
            // then needs a dark ink to stay readable.
            TextField(prompt, text: $library.search,
                      prompt: Text(prompt).font(LiveTVScopeLabel.font(20, .body))
                        .foregroundStyle(searchFocus ? Color.black.opacity(0.55) : Color.white.opacity(0.55)))
                .textFieldStyle(.plain).font(LiveTVScopeLabel.font(20, .body))
                .frame(height: Self.searchFieldHeight)
                .focused($searchFocus)
                .background(DeskFocusReport { focused in
                    FluxFocusLedger.shared.report(DeskZone.searchID, focused: focused)
                    if focused, remoteHold == DeskZone.searchID { remoteHold = nil }
                })
                .onSubmit { library.rememberSearch(); searchFocus = false; focusFirstItem() }
        }
        .padding(.leading, Desk.tv(16)).padding(.trailing, Desk.tv(5)).padding(.vertical, Desk.tv(4))
        // Empty, the field shows a platter of the system some 74 points
        // high, which would pass above and below the glass: it stays inside.
        .clipShape(RoundedRectangle(cornerRadius: Desk.tv(26), style: .continuous))
        .fluxWindow(radius: Desk.tv(26))
        .overlay {
            RoundedRectangle(cornerRadius: Desk.tv(26), style: .continuous)
                .strokeBorder(.selectionFrame.opacity(searchFocus ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false)
        }
        .accessibilityIdentifier("desk-search")
        #else
        let selected = focusID == DeskZone.searchID && focusShown && !searchFocus
        return HStack(spacing: Desk.tv(10)) {
            // A remote selects the field as a control; OK then places the cursor in it.
            Image(systemName: "magnifyingglass").foregroundStyle(selected ? .primary : .secondary)
                .fluxFocus(nativeFocus, id: DeskZone.searchID).id(DeskZone.searchID)
            TextField(prompt, text: $library.search)
                .textFieldStyle(.plain)
                .focused($searchFocus).onSubmit { library.rememberSearch(); searchFocus = false; focusFirstItem() }
            if !library.search.isEmpty {
                Button { library.search = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary) }
                    .buttonStyle(.plain).accessibilityLabel("Effacer la recherche")
            }
        }
        // As tall as the field of a television.
        .font(LiveTVScopeLabel.font(20, .body)).padding(.horizontal, Desk.tv(16))
        .frame(minHeight: Self.searchFieldHeight + 2 * Desk.tv(4))
        .fluxWindow(radius: Desk.tv(26))
        .overlay {
            RoundedRectangle(cornerRadius: Desk.tv(26), style: .continuous)
                .strokeBorder(.selectionFrame.opacity(selected ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false)
        }
        .accessibilityIdentifier("desk-search")
        #endif
    }

    private func measuredCatalogSearch(short: Bool = false) -> some View {
        HStack(spacing: Desk.pt(6)) {
            deskSearchField(short: short).deskLayoutProbe("catalog-search-field")
            if library.searchScreen {
                Button { personalSearchShown = true } label: { Image(systemName: "line.3.horizontal.decrease") }
                    .accessibilityLabel(personalText("Filtres de recherche", "Search filters"))
                    .accessibilityIdentifier("personal-search-filters")
            }
        }
    }

    /// The text of the search field of the line above the catalogue, and
    /// of the field that filters the categories of the column (0.9.18).
    static var searchFieldHeight: CGFloat { Desk.tv(44) }
    static var fineFieldHeight: CGFloat { Desk.tv(40) }
    /// The search field leaves the rest of its line to the picture behind
    /// the screen (0.9.18): "favoriser fond et jaquette", David, 28/11.
    static var searchFieldWidest: CGFloat { Desk.tv(600) }

    /// Title, search, pages and reload: with Back and Home, the top zone. It
    /// holds on one line wherever the column is wide enough, so that the
    /// catalogue starts as high as it can: with what the screen holds under
    /// its name, then without it, and on two lines only in a narrow column.
    private var deskTopBand: some View {
        let preset = favoritesMode ? library.selectedPreset : nil
        let bandIDs: Set<String> = [DeskZone.searchID,
                                    "catalog-axis", "reload", "favorite-dock", "favorite-rename", "favorite-rename-save",
                                    "favorite-rename-cancel", "favorite-delete", "favorite-delete-cancel", "favorite-delete-confirm"]
        let key = TopBandKey(title: deskTitle, subtitle: deskSubtitle, search: library.search, searching: searchFocus,
                             kind: library.contentKind,
                             axis: catalogScrollAxis,
                             reloadable: !(library.selectedSourceID == nil || library.isLoading),
                             presetID: preset?.id, presetName: preset?.name, presetLocked: preset.map { !Self.isOwnList($0) } ?? true,
                             presetDocked: preset.map { library.displayDockShelf.showsStack($0.id) } ?? false,
                             renaming: renamingList, confirming: confirmingListDeletion, listName: newListName,
                             listInvalid: listNameInvalid, naming: listNameFocus,
                             keyboard: focusShown ? shownFocusID.flatMap { bandIDs.contains($0) ? $0 : nil } : nil,
                             zone: zoneMode && deskZoneEntry(.top) != nil ? zoneFocus == .top : nil,
                             lit: partLit(.top), theme: theme, rich: richGlass)
        return HStack(spacing: Desk.pt(8)) {
            if columnFolded {
                DeskColumnHeader(title: "", backTitle: deskBackTitle, back: { deskLeaveScreen() },
                                 home: { showHome() }, holdBack: { holdBack() },
                                 focusedID: focusShown ? shownFocusID : nil, systemFocus: nativeFocus)
                    .fixedSize()
            }
            FluxStable(key) { deskTopBandBody }.equatable()
            // The plan of the parts closes this row, at the height of its keys
            // and on the edge of the panel under it. The grid keeps the full width.
            // The player is one part (David, 2/12): a film keeps its catalogue
            // mounted behind it, out of sight, and the plan leaves the row with it.
            if page != .player { catalogueZoneMap.padding(.leading, Desk.pt(8)) }
        }
        .deskLayoutProbe("catalog-top-band")
    }

    /// What the line above the catalogue is drawn from.
    private struct TopBandKey: Equatable {
        let title: String
        let subtitle: String
        let search: String
        let searching: Bool
        let kind: IPTVMediaKind
        let axis: CatalogScrollAxis
        let reloadable: Bool
        /// A list of favourites on screen, and what can be done with it.
        let presetID: String?
        let presetName: String?
        let presetLocked: Bool
        /// Shown in the dock as a folder.
        let presetDocked: Bool
        let renaming: Bool
        let confirming: Bool
        let listName: String
        let listInvalid: Bool
        let naming: Bool
        /// Selected with the keyboard; a television shows its own focus.
        let keyboard: String?
        let zone: Bool?
        /// The band holds the remote: its edge is lit.
        let lit: Bool
        let theme: VideoClubTheme
        let rich: Bool
    }

    /// Rebuilt only when what it shows changes. The first of its three
    /// arrangements that fits is chosen from widths measured once
    /// (`DeskTopBandChooser`): neither a move of the remote in the catalogue
    /// nor a layout of the screen asks it again.
    private var deskTopBandBody: some View {
        FluxProbe.hit("band")
        return DeskTopBandChooser(titled: deskTitleBlock(subtitle: true), bare: deskTitleBlock(subtitle: false)) { arrangement, measured in
            switch arrangement {
            case .wide: deskTopLine(subtitle: true, actions: measured)
            case .tight: deskTopLine(subtitle: false, actions: measured)
            case .stacked:
                VStack(alignment: .leading, spacing: Desk.pt(12)) {
                    deskTitleRow(actions: measured)
                    measuredCatalogSearch()
                }
            }
        }
        .overlay {
            zoneFrame(.top, radius: Desk.pt(20), outset: 6, labelled: false)
                #if os(tvOS)
                // The focus halo may grow sideways, but must respect the TV's top overscan.
                .padding(.top, 6)
                #endif
        }
        // Up from anywhere in the catalogue reaches this line, and Down
        // from it what stands under it, whatever their alignment.
        .deskFocusSection()
    }
    private func deskTopLine(subtitle: Bool, actions measured: @escaping (CGFloat) -> Void) -> some View {
        let search = Desk.pt(subtitle ? DeskTopBandFit.wideSearch : DeskTopBandFit.tightSearch)
        return HStack(alignment: .center, spacing: Desk.pt(DeskTopBandFit.spacing)) {
            // The title takes its own width and no more; the search takes
            // what remains of the line up to its widest, and leaves the rest
            // to the picture behind the screen (0.9.18).
            deskTitleBlock(subtitle: subtitle).frame(maxWidth: Desk.pt(DeskTopBandFit.titleLimit), alignment: .leading)
                .fixedSize(horizontal: true, vertical: false)
            measuredCatalogSearch(short: !subtitle)
                .frame(minWidth: search, idealWidth: search, maxWidth: Self.searchFieldWidest)
            Spacer(minLength: 0)
            deskTopActionRow(measured)
        }
        .padding(.horizontal, Desk.pt(DeskTopBandFit.edge))
    }

    // MARK: Television

    /// Categories, then the channels, then the picture and what is known of
    /// the selected channel.
    /// The channels in tiles beside the column (0.9.18), the preview in the
    /// tile of the selected channel: "notre systeme 3 colonnes avec apercu a
    /// part c nase" (David, 28/11). Select watches the channel, a long press
    /// opens its lists.
    var liveDeskCatalogue: some View {
        let showsGuide = showingLiveGuide && !library.searchScreen && !favoritesMode
        return FluxGlassGroup {
            HStack(alignment: .top, spacing: deskColumnGap) {
                deskColumn
                    .deskLayoutProbe("catalog-sidebar")
                if showsGuide {
                    ProgrammeGuideView(
                        progress: library.guideProgress,
                        channels: visibleSlice,
                        initial: previewItem ?? visible.first,
                        startsOnChannel: false,
                        mode: .embedded,
                        filterTitle: liveGuideFilterTitle,
                        sliceToken: liveGuideSliceToken,
                        listRevision: library.catalogResults.revision,
                        controller: guideController,
                        onExitToColumn: { exitLiveGuideToColumn() },
                        watch: { item in playItem(item) },
                        close: { closeLiveGuide() }
                    )
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                    .deskLayoutProbe("catalog-main-panel")
                    .deskFocusSection()
                } else {
                    VStack(alignment: .leading, spacing: Desk.pt(8)) {
                        deskTopBand
                        Group { liveNotices }.deskFocusSection()
                        liveDeskChannels
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                    .deskLayoutProbe("catalog-main-panel")
                    .deskFocusSection()
                }
            }
        }
        .padding(catalogueSideInsets)
        .overlayPreferenceValue(CatalogLiftAnchor.self) { entry in
            if let entry = liveLift(entry) { catalogForeground(entry).allowsHitTesting(false) }
        }
        #if os(macOS)
        .onChange(of: modalOpen) { _, open in
            if open { hoveredCatalogItemID = nil }
        }
        .onChange(of: scenePhase) { _, phase in
            if phase != .active { hoveredCatalogItemID = nil }
        }
        .onDisappear { hoveredCatalogItemID = nil }
        #endif
        .deskBoxed()
    }

    /// The tile drawn above the channels: the one under the remote; once the
    /// remote has left the list, the one whose preview plays on ("on perd
    /// l'aperçu si on sort de la liste, c pas bon non plus", David, 28/11).
    /// Between the two, the tile is told first that it has lost the remote and
    /// the screen after it: its picture is kept meanwhile, so that its view,
    /// and what VLCKit draws in it, is never built again.
    private func liveLift(_ entry: CatalogLiftAnchor.Entry?) -> CatalogLiftAnchor.Entry? {
        #if os(tvOS)
        if let entry, entry.focused { liveLiftMemory.entry = entry; return entry }
        if let entry, entry.item.id == previewID { liveLiftMemory.entry = entry; return entry }
        guard automaticLivePreview, var kept = liveLiftMemory.entry, kept.item.id == previewID, focusID == kept.item.id,
              mountedBrowseFocusTargets.contains(kept.item.id) else { return nil }
        kept.focused = false
        return kept
        #else
        return entry
        #endif
    }

    /// The visual selection is painted once above the entire catalogue. Its cell keeps
    /// the actual focus and hit target, and scroll clipping still applies to ordinary rows.
    private func catalogForeground(_ entry: CatalogLiftAnchor.Entry) -> some View {
        GeometryReader { proxy in
            let cell = proxy[entry.bounds]
            let item = entry.item
            let scale = !entry.focused ? 1 : item.kind == .live ? Desk.liveSelectionScale : catalogLook == .large ? Desk.largeSelectionScale : Desk.catalogSelectionScale
            let size = CGSize(width: cell.width * scale, height: cell.height * scale)
            // With its name under it, the sleeve grows upward and to the
            // sides: its foot stays where it was, above the first line.
            let rise = item.kind != .live && sleeveNames == .shown ? (size.height - cell.height) / 2 : 0
            ZStack(alignment: .topTrailing) {
                if item.kind == .live {
                    LiveTVChannelTile(item: item, number: (visibleSlice.index(of: item.id) ?? 0) + 1,
                                      favorite: library.isFavorite(item), highlighted: true, accent: themeAccent,
                                      width: cell.width, preview: livePreview)
                        .frame(width: cell.width, height: cell.height)
                        .scaleEffect(scale)
                        .frame(width: size.width, height: size.height)
                        .overlay { if entry.focused { FluxSelectionFrame(radius: LiveTVChannelTile.radius * scale) } }
                } else {
                    CatalogSleeveArtwork(item: item, titled: true, fillsCell: true, size: catalogLook == .large ? .finest : .sleeve)
                        .frame(width: size.width, height: size.height)
                        .overlay(FluxSelectionFrame(radius: CatalogSleeveArtwork.radius))
                        #if os(macOS) && FLUX_CATALOG_UI_TESTING
                        .background(CatalogDetailControlFrameProbe(identifier: "sleeve-lift-" + item.id).allowsHitTesting(false))
                        #endif
                        .overlay(alignment: .bottom) {
                            if let history = playback.history.entries[library.historyID(for: item)], history.resumable {
                                ProgressView(value: history.fraction).tint(themeAccent)
                                    .padding(.horizontal, Desk.tv(12)).padding(.bottom, Desk.tv(10))
                            }
                        }
                    if library.isFavorite(item) {
                        Image(systemName: "star.fill").foregroundStyle(.yellow)
                            .padding(Desk.tv(9)).background(.black.opacity(0.75), in: Circle()).padding(Desk.tv(13))
                    }
                }
            }
            .id(item.id)
            .allowsHitTesting(false).accessibilityHidden(true)
            .frame(width: size.width, height: size.height)
            #if os(macOS)
            .overlay(alignment: .topTrailing) {
                if item.kind != .live {
                    HStack(spacing: Desk.tv(8)) {
                        FluxHoldButton(hold: { quickFavorite(item) }, action: { chooseFavorites(item) }) {
                            Image(systemName: library.isFavorite(item) ? "star.fill" : "star")
                        }.accessibilityLabel("Choisir les favoris et les listes")
                        Button { chooseFavorites(item) } label: { Image(systemName: "ellipsis") }
                            .accessibilityLabel("Listes et options")
                    }.font(Desk.font(.headline)).buttonStyle(.bordered).padding(Desk.tv(12))
                }
            }
            #endif
            #if os(tvOS) && FLUX_CATALOG_UI_TESTING
            .background(TVCatalogControlFrameProbe(identifier: "catalog-magnified", reportsGeometry: true).allowsHitTesting(false))
            #endif
            #if os(tvOS)
            .position(liftCentre(of: cell.offsetBy(dx: 0, dy: -rise), size: size, in: proxy))
            #else
            .position(x: cell.midX, y: cell.midY - rise)
            #endif
        }
        #if os(tvOS)
        .allowsHitTesting(false)
        #endif
    }

    #if os(tvOS)
    /// The unclipped selection grows inward at a physical edge of the screen:
    /// the margins a television keeps (`Desk.screenMargins`), not the frame
    /// of the catalogue. Above a dock at the foot of the screen the sleeve
    /// stays centred on its cell, as it is anywhere else.
    private func liftCentre(of cell: CGRect, size: CGSize, in proxy: GeometryProxy) -> CGPoint {
        let origin = proxy.frame(in: .global).origin
        let screen = UIScreen.main.bounds.size, margins = Desk.screenMargins
        let x = min(max(cell.midX, margins.leading - origin.x + size.width / 2),
                    screen.width - margins.trailing - origin.x - size.width / 2)
        let y = min(max(cell.midY, margins.top - origin.y + size.height / 2),
                    screen.height - margins.bottom - origin.y - size.height / 2)
        return CGPoint(x: x, y: y)
    }
    #endif

    /// The column of the section, or the strip it folds to.
    private var deskColumn: some View {
        Group {
            if columnFolded {
                deskRail(.column).deskFocusSection()
                    .transition(.move(edge: .leading).combined(with: .opacity))
            } else {
                deskSidebar.deskFocusSection()
                    .transition(.move(edge: .leading).combined(with: .opacity))
            }
        }
        .deskBoxed()
    }

    private var liveDeskChannels: some View {
        Group {
            if (library.isLoading || library.isFiltering) && visible.isEmpty {
                ProgressView(library.isLoading ? "Chargement des chaînes…" : "Recherche…")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if visible.isEmpty && library.searchScreen {
                searchEmptyState
            } else if visible.isEmpty {
                VStack(spacing: Desk.pt(16)) {
                    Image(systemName: "tv").font(Desk.system(48, .light)).foregroundStyle(themeAccent)
                    Text(favoritesMode ? "Cette liste est vide" : "Aucune chaîne dans cette sélection")
                        .font(Desk.font(.title3, .semibold)).multilineTextAlignment(.center)
                    if favoritesMode {
                        Text("Ajoutez une chaîne depuis son étoile.").font(Desk.font(.callout)).foregroundStyle(.secondary)
                    } else if library.credentialIssue == nil {
                        navButton("Toutes les chaînes", icon: "square.grid.2x2", id: "live-reset") { showAllCatalog() }
                    }
                }.padding(Desk.pt(24)).frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                GeometryReader { geometry in
                    let tiles = liveTileLayout(geometry.size)
                    let across = catalogScrollAxis == .horizontal
                    let pitch = CGFloat(across ? tiles.tileWidth + tiles.columnGap : tiles.rowPitch)
                    let bleed = stripBleed(rows: tiles.rows, gap: CGFloat(across ? tiles.columnGap : tiles.rowGap))
                    ScrollView(catalogScrollAxes) {
                        liveTileRows(tiles)
                            .padding(.horizontal, across ? bleed : Self.tileInset)
                            .padding(.vertical, across ? CGFloat(tiles.rowGap) / 2 : bleed)
                            .fluxStrips(scrolls, pitch: pitch, bleed: bleed, axis: catalogScrollAxis)
                            .fluxPointerList(horizontal: across)
                    }
                    .id(catalogScrollAxis)
                    .fluxRestsOnStrips(pitch, axis: catalogScrollAxis)
                    .fluxBleeds(bleed, axis: catalogScrollAxis)
                    // Whole rows only, as the sleeves since the 0.9.17, from
                    // the top of the panel to its foot: each row keeps the
                    // half of a gap above and under it, and the other half
                    // stands around the frame they scroll in. "pourquoi cette
                    // marge en bas de tableau" (David, 3/12): what whole rows
                    // left of the height was a band under the last one.
                    .padding(.horizontal, across ? Self.tileInset - CGFloat(tiles.columnGap) / 2 : 0)
                    .padding(.vertical, CGFloat(tiles.rowGap) / 2)
                    .frame(width: geometry.size.width, height: geometry.size.height, alignment: .top)
                    .clipped()
                    #if os(macOS) && FLUX_CATALOG_UI_TESTING
                    .background(CatalogDetailControlFrameProbe(identifier: "catalog-grid-viewport").allowsHitTesting(false))
                    #elseif os(tvOS) && FLUX_CATALOG_UI_TESTING
                    .background(TVCatalogControlFrameProbe(identifier: "catalog-grid-viewport", reportsGeometry: true).allowsHitTesting(false))
                    #endif
                    .onChange(of: geometry.size, initial: true) { _, size in
                        if liveChannelArea != size { liveChannelArea = size }
                        let layout = liveTileLayout(size)
                        if columns != layout.columns { columns = layout.columns }
                        if catalogHorizontalRows != layout.rows { catalogHorizontalRows = max(1, layout.rows) }
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        // The channel the preview belongs to and its state, for a flow: the
        // picture itself is hidden from accessibility.
        .overlay(alignment: .topLeading) {
            LiveTVPreviewObserver(preview: livePreview) { preview in
                Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
                    .accessibilityElement().accessibilityLabel("État de l’aperçu")
                    .accessibilityIdentifier("flux-live-preview-state")
                    .accessibilityValue("\(preview.previewedItemID ?? "none") \(String(describing: preview.phase))")
            }
        }
        #endif
        .overlay { zoneFrame(.content, radius: Desk.pt(25)) }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("desk-catalog-viewport")
        .clipShape(RoundedRectangle(cornerRadius: Desk.pt(25), style: .continuous))
        .fluxWindow(radius: Desk.pt(25))
        .deskBoxed()
    }

    /// Keep the first cell of a filtered row mounted while the remote moves from its category.
    /// The visual lift lives in the foreground, independently of these focus targets.
    private func liveTileRows(_ layout: DeskChannelTiles) -> some View {
        #if os(macOS)
        let selectedID = remoteNavigationActive ? focusID : hoveredCatalogItemID
        #else
        let selectedID: String? = nil
        #endif
        return FluxContinuousCatalogGrid(items: visible, axis: catalogScrollAxis, columns: layout.columns,
                                         horizontalRows: max(1, layout.rows), cellWidth: CGFloat(layout.tileWidth),
                                         columnSpacing: CGFloat(layout.columnGap), rowSpacing: CGFloat(layout.rowGap), artwork: .logo) { item in
            liveDeskChannel(item, width: CGFloat(layout.tileWidth), selected: selectedID == item.id)
        }
    }

    /// The tiles of the channels in the frame that holds them (0.9.18): five
    /// a row beside the column of a television, six with the column folded,
    /// in four rows, or three over the dock; the rows share its height.
    private func liveTileLayout(_ area: CGSize) -> DeskChannelTiles {
        DeskChannelTiles.layout(width: Double(max(0, area.width - 2 * Self.tileInset)), height: Double(max(0, area.height)),
                                gap: Double(Self.tileGap), caption: Double(LiveTVChannelTile.captionHeight),
                                rowGap: Double(Self.tileRowGap),
                                smallest: Double(Desk.tv(255)), largest: Double(Desk.tv(374)))
    }
    /// Between two tiles of a row, at the least: the tile under the remote
    /// grows over it.
    static var tileGap: CGFloat { Desk.tv(4) }
    /// Between two rows, above the first and under the last, at the least:
    /// what the tile under the remote gains on each side, and its frame. It
    /// then covers neither the name of the tile above it nor the edge of the
    /// panel.
    static var tileRowGap: CGFloat { Desk.tv(18) }
    /// Insets for regular tiles. The selected tile is drawn above the
    /// viewport, larger by `Desk.liveSelectionScale`: the side inset keeps
    /// the first and the last one of a row inside the frame of the table
    /// when they grow. At 12 points and a ninth larger, their plate crossed
    /// its edge (captures of the 2/12).
    static var tileInset: CGFloat { Desk.tv(18) }

    /// What a channel of the list is drawn from.
    private struct ChannelKey: Equatable {
        let item: IPTVItem
        let number: Int
        /// The full effects: the focus is animated.
        let rich: Bool
        let favorite: Bool
        /// Selected with the keyboard; a television shows its own focus.
        let selected: Bool
        /// On a television, the channel of the preview as the screen was last
        /// drawn: its picture stays once the remote has left the list.
        let previewed: Bool
        let theme: VideoClubTheme
        let reduceMotion: Bool
        /// The width of the tile (`DeskChannelTiles`).
        let width: CGFloat
    }

    private func liveDeskChannel(_ item: IPTVItem, width: CGFloat, selected: Bool) -> some View {
        #if os(tvOS)
        let previewed = automaticLivePreview && previewID == item.id
        #else
        let previewed = false
        #endif
        let key = ChannelKey(item: item, number: (visibleSlice.index(of: item.id) ?? 0) + 1, rich: focusMotion, favorite: library.isFavorite(item),
                             selected: selected, previewed: previewed, theme: theme, reduceMotion: reduceMotion, width: width)
        return FluxStable(key) { liveDeskChannelBody(item, key: key) }.equatable()
    }

    /// Rebuilt only when `key` changes: a move of the remote leaves every
    /// row alone but the two it concerns, which read the focus themselves.
    private func liveDeskChannelBody(_ item: IPTVItem, key: ChannelKey) -> some View {
        FluxProbe.hit("channel")
        return FluxHoldButton(hold: { chooseFavorites(item) }, action: {
            guard !modalOpen else { return }
            // The pointer has already selected the row under it: a click
            // watches that channel. A touch selects first, then watches.
            #if os(macOS)
            selectCard(item)
            #else
            if previewID == item.id { selectCard(item) }
            else { pointerSelect(item.id); setPreview(item) }
            #endif
        }, holdLabel: "Favoris et listes", holdHint: "Maintenir pour choisir les favoris et les listes.") {
            FluxFocused(id: item.id, logical: key.selected) { highlighted in
                LiveTVChannelTile(item: item, number: key.number, favorite: key.favorite, highlighted: highlighted, accent: themeAccent,
                                  width: key.width, preview: nil)
                    .background {
                        if highlighted || key.previewed {
                            Color.clear.anchorPreference(key: CatalogLiftAnchor.self, value: .bounds) { CatalogLiftAnchor.Entry(item: item, bounds: $0, focused: highlighted) }
                        }
                    }
                    #if os(tvOS)
                    .animation(key.reduceMotion || !key.rich ? nil : .easeOut(duration: 0.12), value: highlighted)
                    #else
                    .animation(key.reduceMotion ? nil : .spring(response: 0.26, dampingFraction: 0.8), value: highlighted)
                    #endif
            }
        }
        .buttonStyle(FluxBareButtonStyle()).fluxFocus(nativeFocus, id: item.id, quiet: true).id(item.id)
        .accessibilityLabel(item.name)
        .accessibilityHint("Le pointeur affiche l’aperçu. Cliquer pour regarder. Appui long pour les favoris.")
        .accessibilityIdentifier("live-channel-\(item.id)")
        #if os(tvOS)
        .onAppear { browseFocusTargetAppeared(item.id) }
        .onDisappear { mountedBrowseFocusTargets.disappeared(item.id) }
        // Right on the last tile of a row reads on to the next one, as the
        // sleeves of the films (0.9.18).
        .onMoveCommand { direction in handleCatalogMove(direction, from: item.id) }
        #if FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "live-channel-\(item.id)").allowsHitTesting(false))
        #endif
        #else
        .contextMenu {
            Button("Regarder", systemImage: "play.fill") { selectCard(item) }
            Button("Favoris et listes", systemImage: "star") { chooseFavorites(item) }
        }
        .contentShape(Rectangle())
        .accessibilityAddTraits(key.selected ? .isSelected : [])
        .background { catalogPointerArea(item) }
        .onDisappear { if hoveredCatalogItemID == item.id { hoveredCatalogItemID = nil } }
        #endif
    }

    #if os(macOS)
    /// The row or sleeve under the pointer becomes the selection. During
    /// keyboard navigation the list scrolls under a pointer that has not
    /// moved: that pointer selects nothing.
    private func catalogPointerArea(_ item: IPTVItem) -> some View {
        CatalogCellPointerArea { inside in
            if inside { deskHover(item) }
            else if hoveredCatalogItemID == item.id { hoveredCatalogItemID = nil }
        }
    }

    func deskHover(_ item: IPTVItem) {
        // Under an open folder of the dock the screen is out of reach.
        guard !modalOpen, heldItem == nil, entranceItem == nil, page == .catalogue, dockFan == nil else { return }
        if remoteNavigationActive, let rest = keyboardPointer, rest == NSEvent.mouseLocation { return }
        if hoveredCatalogItemID != item.id { hoveredCatalogItemID = item.id }
        guard remoteNavigationActive || focusID != item.id || previewID != item.id else { return }
        pointerSelect(item.id); setPreview(item)
    }
    #endif

    // MARK: Films and series

    var mediaDeskCatalogue: some View {
        FluxGlassGroup {
            HStack(alignment: .top, spacing: deskColumnGap) {
                deskColumn
                    .deskLayoutProbe("catalog-sidebar")
                VStack(alignment: .leading, spacing: Desk.pt(8)) {
                    deskTopBand
                    Group { liveNotices }.deskFocusSection()
                    mediaDeskContent
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                .deskLayoutProbe("catalog-main-panel")
                .deskFocusSection()
            }
        }
        .padding(catalogueSideInsets)
        .overlayPreferenceValue(CatalogLiftAnchor.self) { entry in
            if let entry { catalogForeground(entry) }
        }
        #if os(macOS)
        .onChange(of: heldItem?.id) { _, id in if id != nil { hoveredCatalogItemID = nil } }
        .onChange(of: modalOpen) { _, open in if open { hoveredCatalogItemID = nil } }
        .onChange(of: scenePhase) { _, phase in if phase != .active { hoveredCatalogItemID = nil } }
        .onDisappear { hoveredCatalogItemID = nil }
        #endif
        .deskBoxed()
    }

    private var mediaDeskContent: some View {
        Group {
            if (library.isLoading || library.isFiltering) && visible.isEmpty {
                ProgressView(library.isLoading ? "Chargement du catalogue…" : "Recherche…")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if visible.isEmpty && library.searchScreen && library.credentialIssue == nil {
                searchEmptyState
            } else if visible.isEmpty {
                VStack(spacing: Desk.pt(16)) {
                    Image(systemName: library.contentKind == .movie ? "film" : "square.stack.3d.up")
                        .font(Desk.system(48, .light)).foregroundStyle(themeAccent)
                    Text(library.credentialIssue != nil ? "Source à reconnecter" : favoritesMode ? "Cette liste est vide" : "Aucun titre dans cette sélection")
                        .font(Desk.font(.title3, .semibold))
                    if favoritesMode {
                        Text("Ajoutez un titre depuis son étoile.").font(Desk.font(.callout)).foregroundStyle(.secondary)
                    }
                }.frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                GeometryReader { geometry in
                    let layout = selectionBannerLayout(geometry.size)
                    VStack(alignment: .leading, spacing: Self.bannerGap) {
                        // It follows the selection by itself: a move of the remote
                        // along the sleeves does not rebuild the screen around it.
                        FluxBrowseReader(selection: browse) {
                            SelectionBanner(item: selectionTitle, placeholder: bannerPlaceholder, stage: selectionStage,
                                            favorite: selectionTitle.map { library.isFavorite($0) } ?? false,
                                            accent: themeAccent,
                                            storyLines: SelectionBanner.storyLines(height: layout.height),
                                            textWidth: geometry.size.width * 0.6, low: false)
                        }
                        .padding(.horizontal, Desk.pt(4))
                        .frame(height: layout.height)
                        mediaCatalogGrid(horizontalRows: layout.rows).overlay { zoneFrame(.content, radius: Desk.pt(22)) }
                    }
                    // Two rows of sleeves are sized to this height.
                    .onChange(of: geometry.size.height, initial: true) { _, height in
                        if abs(catalogueAreaHeight - height) > 0.5 { catalogueAreaHeight = height }
                    }
                }
            }
        }
        .deskBoxed()
    }

    /// The banner takes what the catalogue leaves above whole rows of its
    /// sleeves (0.9.17): folded, two rows at least, and as many as stand
    /// under its least height; unfolded, one. The frame of the sleeves
    /// holds whole rows only, and nothing stands cut at its foot ("j'aime
    /// pas les jaquette hors cadre en base", David, 28/11). The banner is
    /// never less than its name, its facts, three lines of the story and
    /// who made it.
    ///
    /// The grid uses the same rows that reserve its height: measuring them
    /// again from its own frame could lose one to a rounding.
    private func selectionBannerLayout(_ size: CGSize) -> (height: CGFloat, rows: Int) {
        let layout = catalogCells.underBanner(height: Double(size.height), width: Double(size.width), columns: columns,
                                              floor: Double(selectionBannerFloor), gap: Double(Self.bannerGap))
        return (CGFloat(layout.banner), layout.rows)
    }

    /// The least the banner takes: its name, its facts, three lines of the
    /// story and who made it (`SelectionBanner.storyLines`).
    private var selectionBannerFloor: CGFloat { SelectionBanner.height(storyLines: 3) }
    /// Between the banner and the sleeves beneath it.
    static var bannerGap: CGFloat { Desk.pt(6) }

    /// What the banner says before a title is selected.
    private var bannerPlaceholder: (title: String, line: String) {
        let what: String
        switch library.contentKind {
        case .live: what = "une chaîne"
        case .movie: what = "un film"
        case .series: what = "une série"
        }
        return (deskTitle, InterfaceLanguage.format("Choisissez %@ : son résumé et son image s’affichent ici.", InterfaceLanguage.text(what)))
    }
}
#endif

#if os(tvOS)
/// The tile of the channels last drawn above the list (`liveLift`).
@MainActor private final class LiveLiftMemory { var entry: CatalogLiftAnchor.Entry? }
#endif

private struct CatalogLiftAnchor: PreferenceKey {
    struct Entry {
        let item: IPTVItem
        let bounds: Anchor<CGRect>
        /// Under the remote, or only the channel whose preview plays on.
        var focused = true
    }
    static var defaultValue: Entry? { nil }
    static func reduce(value: inout Entry?, nextValue: () -> Entry?) {
        guard let next = nextValue(), next.focused || value?.focused != true else { return }
        value = next
    }
}

/// Keeps the ordinary Button activation (including accessibility) and consumes
/// the release after a long press. Pins and lists use only the short action.
struct FluxHoldButton<Label: View>: View {
    let hold: (() -> Void)?
    let action: () -> Void
    var holdLabel = "Ajouter aux favoris"
    var holdHint = "Maintenir pour ajouter aux favoris"
    @ViewBuilder let label: () -> Label
    @State private var consumed = false

    @ViewBuilder var body: some View {
        if let hold {
            Button {
                if consumed { consumed = false } else { action() }
            } label: {
                label()
                    #if os(tvOS)
                    .modifier(FluxSelectHold(began: { consumed = false }, held: {
                        consumed = true
                        hold()
                    }))
                    #endif
            }
            #if !os(tvOS)
            .onLongPressGesture(minimumDuration: 0.65, perform: {
                consumed = true
                hold()
            }, onPressingChanged: { pressing in
                if pressing { consumed = false }
            })
            #endif
            .accessibilityAction(named: Text(LocalizedStringKey(holdLabel))) { hold() }
            .accessibilityHint(Text(LocalizedStringKey(holdHint)))
        } else {
            Button(action: action, label: label)
        }
    }
}

/// The episodes before the one started, not yet watched, and where the answer is kept.
private struct EarlierEpisodesOffer: Equatable {
    let session: UUID
    let ids: [String]
    let key: String
}
