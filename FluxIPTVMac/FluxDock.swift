import SwiftUI

extension View {
    @ViewBuilder func deskLayoutProbe(_ id: String) -> some View {
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        self.background(CatalogDetailControlFrameProbe(identifier: id).allowsHitTesting(false))
        #elseif os(tvOS) && FLUX_CATALOG_UI_TESTING
        self.background(TVCatalogControlFrameProbe(identifier: id, reportsGeometry: true).allowsHitTesting(false))
        #else
        self
        #endif
    }
}

extension FluxDockItem {
    var symbol: String {
        switch self {
        case .live: "tv.fill"
        case .movie: "film.fill"
        case .series: "square.stack.3d.up.fill"
        case .search: "magnifyingglass"
        case .favorites: "star.fill"
        case .settings: "gearshape.fill"
        }
    }
    var tint: Color {
        switch self {
        case .live: .cyan
        case .movie: .orange
        case .series: .purple
        case .search: Color(red: 0.30, green: 0.86, blue: 0.72)
        case .favorites: .yellow
        case .settings: Color(red: 0.62, green: 0.68, blue: 0.80)
        }
    }
}

/// Sizes shared by the bar and by the screen that leaves room for it. The
/// regular form holds the destinations with their labels; the hero form is
/// the bar of the home screen, in the middle of the window and scaled to
/// its width.
struct FluxDockMetrics: Equatable {
    enum Form: Equatable { case regular, hero(CGFloat) }
    let form: Form
    /// The icons of a long bar shrink a little to hold in the window, never
    /// below `floor`: a television is read from the sofa.
    let shrink: CGFloat
    /// The bar of the home screen stands on several rows: its icons grow
    /// less, so that those of one row do not reach into the row above.
    let crowded: Bool
    static let floor: CGFloat = 0.82
    init(_ position: FluxDockPosition, shrink: CGFloat = 1) {
        form = .regular
        self.shrink = max(Self.floor, min(1, shrink))
        crowded = false
    }
    init(hero scale: CGFloat, crowded: Bool = false) {
        form = .hero(max(Self.heroFloor, min(Self.heroLimit, scale))); shrink = 1
        self.crowded = crowded
    }

    /// The bar of a television, read from the sofa; a Mac draws the same
    /// at the size of its window.
    static var screenUnit: CGFloat { Desk.unit }
    static var heroLimit: CGFloat { 1.62 * Desk.scale }
    /// A bar of the home screen that holds many icons stays larger than
    /// the bar of the other screens.
    static var heroFloor: CGFloat { 0.6 * Desk.scale }

    var hero: Bool { unit != nil }
    private var unit: CGFloat? {
        if case .hero(let scale) = form { return scale }
        return nil
    }
    private var k: CGFloat { Self.screenUnit * shrink }

    var cell: CGSize {
        if let unit { return CGSize(width: 138 * unit, height: 150 * unit) }
        // The larger names of a television need their own height.
        return CGSize(width: 74 * k, height: 72 * k + Desk.tv(8))
    }
    var spacing: CGFloat { unit.map { 10 * $0 } ?? 4 * k }
    var platePadding: CGFloat { unit.map { 20 * $0 } ?? 9 * k }
    var tile: CGFloat { unit.map { 96 * $0 } ?? 50 * k }
    var glyph: CGFloat { unit.map { 44 * $0 } ?? 25 * k }
    var tileRadius: CGFloat { unit.map { 27 * $0 } ?? 15 * k }
    /// Names stay readable from a sofa, whatever the size of the icons.
    var label: CGFloat { max(unit.map { 15.5 * $0 } ?? 11 * k, Desk.tv(18)) }
    var fanSide: CGFloat { tile * 0.82 }
    var fanGap: CGFloat { max(label * 0.72, fanSide * 0.17) }
    var fanClearance: CGFloat { platePadding + max(label, tile * 0.16) }
    var labelSpacing: CGFloat { unit.map { 11 * $0 } ?? 5 * k }
    var radius: CGFloat { unit.map { 46 * $0 } ?? 28 * k }
    /// The icons of the home screen grow as much as those of the bar: the
    /// same wave under the same selection.
    var maximumScale: Double { hero ? (crowded ? 1.22 : 1.36) : 1.42 }
    /// Room of the divider between two parts of the bar, and its line.
    var gap: CGFloat { unit.map { 22 * $0 } ?? 12 * k }
    var rule: CGFloat { max(1.5, (unit ?? k) * 1.5) }
    /// Middle of the icons across the bar, from the top of a cell: the
    /// name under them moves it off the middle of the cell.
    var tileCenter: CGFloat {
        let content = tile + labelSpacing + label * 1.2
        return (cell.height - content) / 2 + tile / 2
    }
    /// Transparent room around the plate for magnified icons. It tracks the
    /// pointer but never receives a click.
    var growth: CGFloat { unit.map { 62 * $0 } ?? 40 * k }
    static var edgeMargin: CGFloat { Desk.tv(10) }

    /// Where the name above the bar of the home screen ends, from the top
    /// of its first row. "labels plus haut (favoris...) sur ecran accueil,
    /// sinon collision avec icone" (David, 27/11): the loupe grows the
    /// whole cell from its bottom edge, name included, and the selected
    /// icon rose above the end of the name. The name now ends clear of it,
    /// with room for the lean under the thumb, and never lower than before.
    func heroNameBottom(zoom: FluxDockZoom) -> CGFloat {
        guard let unit else { return 0 }
        let tileTop = tileCenter - tile / 2
        let reached = growth + platePadding + cell.height
            - (cell.height - tileTop) * CGFloat(zoom.maximumScale(base: maximumScale))
        return min(growth - 18 * unit, reached - 14 * unit)
    }
    /// How much higher than in the 0.9.6 that name stands.
    func heroNameRise(zoom: FluxDockZoom) -> CGFloat {
        guard let unit else { return 0 }
        return growth - 18 * unit - heroNameBottom(zoom: zoom)
    }

    /// Width or height that the screen must leave free on the bar's edge.
    static func thickness(_ position: FluxDockPosition) -> CGFloat {
        let metrics = FluxDockMetrics(position)
        // The screens end clearly above the plate: nothing touches it.
        return (position.isVertical ? metrics.cell.width : metrics.cell.height) + metrics.platePadding * 2 + edgeMargin + Desk.pt(16)
    }
    /// Length of the plate along its axis, for a given number of icons and
    /// of dividers between them.
    func length(count: Int, breaks: Int = 0, vertical: Bool) -> CGFloat {
        let extent = vertical ? cell.height : cell.width
        return CGFloat(count) * extent + CGFloat(max(0, count - 1)) * spacing + CGFloat(breaks) * gap + platePadding * 2
    }
    /// Icons that hold in `room` at the smallest size they may take.
    static func capacity(_ position: FluxDockPosition, room: CGFloat, breaks: Int) -> Int {
        let metrics = FluxDockMetrics(position, shrink: floor)
        let extent = position.isVertical ? metrics.cell.height : metrics.cell.width
        let free = room - metrics.platePadding * 2 - CGFloat(breaks) * metrics.gap + metrics.spacing
        // A room that is not measured yet holds everything.
        let count = free / (extent + metrics.spacing)
        return count.isFinite && count < 1_000 ? max(0, Int(count)) : 1_000
    }
    /// What the icons shrink by for the bar to hold in `room`.
    static func shrink(_ position: FluxDockPosition, count: Int, breaks: Int, room: CGFloat) -> CGFloat {
        let natural = FluxDockMetrics(position).length(count: count, breaks: breaks, vertical: position.isVertical)
        return max(floor, min(1, room / max(1, natural)))
    }
    /// Scale of the bar of the home screen for these icons in this room,
    /// worked out in the points of a television.
    /// `count` and `breaks` are those of its longest row; `rise`, how much
    /// higher the name stands above a large loupe, at the scale of one.
    static func heroScale(count: Int, breaks: Int, width: CGFloat, height: CGFloat, rows: Int = 1,
                          rise: CGFloat = 0) -> CGFloat {
        // The length of the bar at the scale of one, in those points.
        let natural = CGFloat(count) * 138 + CGFloat(max(0, count - 1)) * 10 + CGFloat(breaks) * 22 + 40
        let share = max(0.01, Desk.scale)
        // What the name above the bar and one row take, then each row more.
        let tall = 620 + rise + CGFloat(max(0, rows - 1)) * 222
        // 128: the room where the icons grow, on both sides of the plate.
        let fitted = min((width / share - 96) / (natural + 128), (height / share - 120) / tall)
        return share * min(1.2, max(0.6, fitted))
    }
    /// Icons that the row of the home screen holds before they would be
    /// drawn smaller than `scale` of their size: twelve of them on a
    /// television at close to nine tenths.
    static func heroRowCapacity(width: CGFloat, scale: CGFloat = 0.88) -> Int {
        let share = max(0.01, Desk.scale)
        // Two dividers of 22, the plate and the room where the icons grow.
        let free = (width / share - 96) / scale - 128 - 40 - 44 + 10
        return max(6, Int(free / 148))
    }
}

/// One icon of the bar, as it is drawn. The picture of a title comes from
/// the catalogue each time: the bar keeps identifiers and names only.
struct DockTile: Identifiable, Equatable {
    enum Face: Equatable {
        case destination(FluxDockItem)
        /// A channel, a film, a series, a season or an episode. `item` is
        /// nil when the catalogue no longer holds it.
        case title(IPTVItem?, kind: IPTVMediaKind, badge: String?, progress: Double?)
        /// A list of favourites, or the shortcuts that found no room.
        case folder(covers: [IPTVItem], count: Int, symbol: String)
    }
    let entry: DockEntry
    /// Under the icon.
    let name: String
    /// The whole name, for the bubble above the icon and for VoiceOver.
    let full: String
    let face: Face
    var id: String { entry.id }
    var destination: FluxDockItem? {
        if case .destination(let item) = entry { return item }
        return nil
    }
    var tint: Color {
        switch face {
        case .destination(let item): item.tint
        case .title(_, let kind, _, _): FluxDockItem(kind: kind).tint
        case .folder: FluxDockItem.favorites.tint
        }
    }
    /// The second action beside Move, when the icon has its own settings.
    var holdTitle: String? {
        switch entry {
        case .destination, .more: nil
        case .folder, .stack: "Raccourcis et dossiers"
        case .shortcut, .resume, .recent: "Favoris, listes et dock"
        }
    }
    var holdHint: String {
        holdTitle == nil ? "Maintenir pour déplacer dans le dock." : "Maintenir pour déplacer ou gérer cette icône."
    }
}

/// A row of an open folder: a title, a folder kept inside it, or the way
/// back to the folder it was opened from.
struct DockFanRow: Identifiable, Equatable {
    enum Kind: Equatable {
        case title(DockShortcut, item: IPTVItem?)
        /// `covers`: its first titles, when no icon was chosen for it.
        case folder(id: String, name: String, count: Int, symbol: String?, covers: [IPTVItem])
        /// Back to the folder above, or to the titles before these.
        case up(name: String)
    }
    let kind: Kind
    var overflowEntry: DockEntry?

    init(shortcut: DockShortcut, item: IPTVItem?) { kind = .title(shortcut, item: item) }
    init(folder id: String, name: String, count: Int, symbol: String?, covers: [IPTVItem]) {
        kind = .folder(id: id, name: name, count: count, symbol: symbol, covers: covers)
    }
    init(up name: String) { kind = .up(name: name) }

    var id: String {
        if let overflowEntry { return DockEntry.fanPrefix + overflowEntry.id }
        return switch kind {
        case .title(let shortcut, _): DockEntry.fanPrefix + shortcut.id
        case .folder(let id, _, _, _, _): DockEntry.fanFolderPrefix + id
        case .up: DockEntry.fanUpID
        }
    }
    var shortcut: DockShortcut? {
        if case .title(let shortcut, _) = kind { return shortcut }
        return nil
    }
    /// What stands beside its picture.
    var name: String {
        switch kind {
        case .title(let shortcut, _): shortcut.title
        case .folder(_, let name, let count, _, _): "\(name) · \(count)"
        case .up(let name): name
        }
    }
}

/// A folder of the bar, open above it as the fan of a stack of the Dock.
struct DockFan: Equatable {
    /// Icon of the bar that it rises from.
    let anchorID: String
    let title: String
    /// The nearest to the bar first.
    let rows: [DockFanRow]
    /// Titles that the fan has no room for.
    let more: Int
    /// Name of the last row, which opens them all on a screen of their
    /// own; nil for a list of favourites, named from what it holds.
    let listTitle: String?
    /// Picture of the last row: a screen of its own, or the titles that follow.
    var lastSymbol = "arrow.up.forward.square.fill"
    var ids: [String] { rows.map(\.id) + [DockEntry.fanAllID] }
}

#if os(tvOS)
/// The icon of the bar that the remote is moving. While one moves, the bar
/// owns the remote: the screen hands it every key instead of letting the
/// focus of the system look for a neighbour, and nothing else of the screen
/// takes the remote. The edges of the screen did (15/12): with the
/// neighbours out of reach, an arrow found the edge, the screen sent the
/// remote on to the next icon of the saved order, and that icon took it as
/// soon as the move ended.
@MainActor @Observable final class FluxDockMove {
    static let shared = FluxDockMove()
    /// The icon being moved.
    private(set) var id: String?
    @ObservationIgnored private var step: ((MoveCommandDirection) -> Void)?
    @ObservationIgnored private var end: ((Bool) -> Void)?
    /// The icon of a bar that has the remote, and what holding OK on it does.
    @ObservationIgnored private var holder: (id: String, hold: () -> Void)?
    @ObservationIgnored private var repeating: Task<Void, Never>?

    func begin(_ id: String, step: @escaping (MoveCommandDirection) -> Void, end: @escaping (Bool) -> Void) {
        self.step = step
        self.end = end
        if self.id != id { self.id = id }
    }
    /// The move of that icon is over, whichever way.
    func ended(_ id: String) {
        guard self.id == id else { return }
        clear()
    }
    /// Something covers the screen, or the pointer went elsewhere: the move
    /// is given up.
    func cancel() { finish(save: false) }
    /// A key of the remote, as the user mapped it, while an icon moves: the
    /// arrows move it, OK, pressed or held, keeps its new place, Back and Home
    /// give it up, and every other key waits for the end of the move.
    func handle(_ action: RemoteKeyAction, phase: RemoteKeyPhase) -> Bool {
        switch action {
        case .up, .down, .left, .right:
            let direction: MoveCommandDirection = action == .up ? .up : action == .down ? .down
                : action == .left ? .left : .right
            switch phase {
            // Held, an arrow keeps moving the icon. The router repeats an
            // arrow the user mapped, unless its hold is taken here.
            case .hold: return false
            case .repeatPress: step?(direction)
            case .press, .nativePress:
                repeating?.cancel()
                step?(direction)
                // An arrow of the remote itself has no repeat of its own.
                if phase == .nativePress { repeatWhileHeld(direction) }
            }
        case .select: finish(save: true)
        case .back, .home: finish(save: false)
        default: break
        }
        return true
    }
    /// The bar learns the end first: whatever the bar does then, no key
    /// stays with a move that is over.
    private func finish(save: Bool) {
        let end = self.end
        clear()
        end?(save)
    }
    private func clear() {
        if id != nil { id = nil }
        step = nil
        end = nil
        repeating?.cancel()
        repeating = nil
    }
    /// A held arrow of the remote moves the icon at the pace of a held
    /// arrow the user mapped (`FluxRemoteKeys`), until it rises.
    private func repeatWhileHeld(_ direction: MoveCommandDirection) {
        repeating = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(FluxRemoteKeys.repeatDelay))
            while !Task.isCancelled, FluxRemoteKeys.shared.holdsDirection, let step = self?.step {
                step(direction)
                try? await Task.sleep(nanoseconds: FluxRemoteKeys.repeatInterval)
            }
        }
    }
    /// An icon of a bar has the remote, or let it go.
    func offer(_ id: String, focused: Bool, hold: (() -> Void)?) {
        if focused, let hold { holder = (id, hold) } else if holder?.id == id { holder = nil }
    }
    /// OK held through the key the user mapped to it: the icon of the bar
    /// that has the remote does what holding the button of the remote does.
    func holdFocusedIcon() -> Bool {
        guard let holder, holder.id == FluxFocusLedger.shared.real else { return false }
        // Once the router has recorded the hold: the router of 0.9.75 writes
        // the key back after this call, and a panel opened during it could
        // leave the key down for the next press.
        let hold = holder.hold
        Task { @MainActor in hold() }
        return true
    }
}
#endif

/// Destination bar in the manner of the system Dock: a plate on one edge of
/// the window, icons that grow under the pointer, an order chosen by
/// dragging; then what the user keeps there, between dividers: shortcuts to
/// titles in named sections, the video in progress and the recents, and
/// lists of favourites as folders that open as a fan.
struct FluxDock: View {
    let tiles: [DockTile]
    /// Icons that a divider precedes.
    var breaks: [Int] = []
    var shrink: CGFloat = 1
    let selection: Set<FluxDockItem>
    let focusedID: String?
    let showsFocus: Bool
    let accent: Color
    let second: Color
    /// Scale of the home screen's bar; nil for the bar on its edge.
    var hero: CGFloat?
    /// One of several rows of the home screen.
    var crowded = false
    var interactive = true
    var measurePlate: ((CGSize) -> Void)?
    /// Icon under the pointer, for a screen that describes it.
    var hover: ((DockTile?) -> Void)?
    /// Frame of the bar while the zones of the screen are shown: nil outside
    /// that overview, true when the bar is the zone being chosen.
    var zoneRing: Bool?
    /// The folder that is open above the bar.
    var fan: DockFan?
    let systemFocus: FocusState<String?>.Binding
    let activate: (DockEntry) -> Void
    /// A long press on a title: its lists and its place in the bar.
    var manage: ((DockEntry) -> Void)?
    var remove: ((DockEntry) -> Void)?
    /// A shortcut dragged to another place of its section.
    var reorder: ((DockShortcut, String, Int) -> Void)?
    var focusFanRow: ((String) -> Void)?
    var closeFan: (() -> Void)?
    var openFanRow: ((DockFanRow) -> Void)?
    var manageFanRow: ((DockFanRow) -> Void)?
    /// The icon chosen for a folder of shortcuts; nil for the pictures of its titles.
    var folderSymbol: ((String, String?) -> Void)?
    var openFanList: (() -> Void)?
    let openSettings: () -> Void
    /// The screen in front, whose theme the bar takes.
    var space: FluxSpace = .live

    @FluxSetting(FluxDockPosition.storageKey) private var position: FluxDockPosition = .defaultValue
    @FluxSetting(FluxDockTheme.storageKey) private var allScreensTheme: FluxDockTheme = .defaultValue
    @FluxSetting(FluxDockThemeChoices.storageKey) private var spaceThemes = ""
    @FluxSetting(FluxThemeScope.storageKey) private var themeScope: FluxThemeScope = .defaultValue
    /// The theme chosen for the screen in front.
    private var chosenTheme: FluxDockTheme { FluxDockThemeChoices.theme(for: space, all: allScreensTheme, stored: spaceThemes) }
    /// The theme the bar is drawn in: the glass when the theme is kept for the windows.
    private var theme: FluxDockTheme { themeScope.dockTheme(chosenTheme) }
    #if !os(tvOS)
    /// The menu of the bar changes the theme of the screen in front: its
    /// own one, or that of all screens when it keeps none.
    private var themeChoice: Binding<FluxDockTheme> {
        Binding(get: { chosenTheme }, set: { chosen in
            if FluxDockThemeChoices.parse(spaceThemes)[space] != nil {
                spaceThemes = FluxDockThemeChoices.setting(chosen, for: space, in: spaceThemes)
            } else {
                allScreensTheme = chosen
            }
        })
    }
    #endif
    @FluxSetting(FluxDockItem.orderKey) private var storedOrder = ""
    /// "zoom plus les icônes du dock … donne le choix dans options plusieurs
    /// tailles à la sélection, look etc" (David, 26/11).
    @FluxSetting(FluxDockZoom.storageKey) private var zoom: FluxDockZoom = .defaultValue
    @FluxSetting(FluxDockSelectionLook.storageKey) private var look: FluxDockSelectionLook = .defaultValue
    private var magnifies: Bool { zoom != .none }
    @FluxSetting(FluxAppearance.motionKey) private var motion = FluxAppearance.motionDefault
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The icons slide and grow over several pictures, each of which lays
    /// the bar out again: a television that is asked for no movement shows
    /// the selected one at once.
    private var still: Bool { reduceMotion || !motion }

    @State private var pointer = 0.0
    @State private var hovering = false
    @State private var hovered: String?
    @State private var dragged: String?
    @State private var dragStartIndex = 0
    @State private var dragTranslation = 0.0
    @State private var suppressActivation = false
    #if os(tvOS)
    /// Where the remote is in the bar, as its icons and the titles of its
    /// folder say it themselves. tvOS 26 does not draw the bar again for a
    /// focus binding read here: on an Apple TV the bar stayed drawn on the
    /// icon of the screen, not magnified, wherever the remote went.
    @State private var remote: String?
    @FluxSetting(DockArrangement.tvOrderKey) private var storedSlots = ""
    @State private var moveTarget = 0
    @State private var choosing: DockTile?
    #endif
    #if FLUX_CATALOG_UI_TESTING && !os(tvOS)
    /// A capture has no pointer: the icon that one is placed on.
    @State private var fixturePointer: Int?
    #endif

    /// The home screen lays its bar out as a bar at the bottom, whatever edge
    /// the user chose for the other screens.
    private var placement: FluxDockPosition { hero == nil ? position : .bottom }
    private var vertical: Bool { placement.isVertical }
    private var metrics: FluxDockMetrics { hero.map { FluxDockMetrics(hero: $0, crowded: crowded) } ?? FluxDockMetrics(position, shrink: shrink) }
    private var magnifier: FluxDockMagnifier {
        let extent = Double(vertical ? metrics.cell.height : metrics.cell.width)
        return FluxDockMagnifier(count: tiles.count, cell: extent, spacing: Double(metrics.spacing),
                                 maximumScale: zoom.maximumScale(base: metrics.maximumScale),
                                 radius: (extent + Double(metrics.spacing)) * 2.2,
                                 breaks: breaks, gap: Double(metrics.gap))
    }
    /// Icons grow away from the edge that holds the bar.
    private var anchor: UnitPoint {
        switch placement {
        case .bottom: .bottom
        case .top: .top
        case .leading: .leading
        case .trailing: .trailing
        }
    }
    private var growthInsets: EdgeInsets {
        let room = metrics.growth
        switch placement {
        case .bottom: return EdgeInsets(top: room, leading: room, bottom: 0, trailing: room)
        case .top: return EdgeInsets(top: 0, leading: room, bottom: room, trailing: room)
        case .leading: return EdgeInsets(top: room, leading: 0, bottom: room, trailing: room)
        case .trailing: return EdgeInsets(top: room, leading: room, bottom: room, trailing: 0)
        }
    }
    /// Icon drawn as selected. The bar learns the focus of a television
    /// by itself: the screen behind it is not rebuilt when the remote moves.
    private var shownID: String? {
        #if os(tvOS)
        remote
        #else
        focusedID
        #endif
    }
    #if os(tvOS)
    /// An icon or a title of the folder has taken the remote, or let it go.
    private func heard(_ id: String, focused: Bool) {
        if focused { if remote != id { remote = id } } else if remote == id { remote = nil }
        FluxDockMove.shared.offer(id, focused: focused, hold: tiles.first { $0.id == id }.flatMap { hold(on: $0) })
    }
    #endif
    /// A remote has no pointer: the icon it selects is the one that grows.
    /// While it walks an open folder, that folder stays the one.
    private var focusIndex: Int? {
        guard let id = shownID else { return nil }
        if let fan, fan.ids.contains(id) { return tiles.firstIndex { $0.id == fan.anchorID } }
        return tiles.firstIndex { $0.id == id }
    }
    private var magnification: Double {
        #if os(tvOS)
        return dragged == nil && focusIndex != nil && magnifies && !reduceMotion ? 1 : 0
        #else
        guard magnifies, dragged == nil, !reduceMotion else { return 0 }
        return hovering || keyboardIndex != nil ? 1 : 0
        #endif
    }
    #if !os(tvOS)
    /// The icon that the keyboard selects grows as the one under the
    /// pointer does, its neighbours with it: the wave of the Dock follows
    /// the arrows when no pointer is on the bar.
    private var keyboardIndex: Int? { showsFocus ? focusIndex : nil }
    #endif
    private var magnifiedPoint: Double {
        #if os(tvOS)
        return focusIndex.map { magnifier.center($0) } ?? pointer
        #else
        #if FLUX_CATALOG_UI_TESTING
        if let fixturePointer, tiles.indices.contains(fixturePointer) { return magnifier.center(fixturePointer) }
        #endif
        if !hovering, let index = keyboardIndex { return magnifier.center(index) }
        return pointer
        #endif
    }
    /// The icon whose whole name is shown above it, as the Dock of a Mac
    /// names what the pointer rests on. A destination has its name under it.
    /// The home screen names it in large above its bar: a bubble there sat
    /// on that name, or on the row above ("collision les titres trop bas",
    /// David, 27/11).
    private var namedID: String? {
        guard fan == nil, dragged == nil, !metrics.hero else { return nil }
        #if os(tvOS)
        let id = showsFocus ? shownID : nil
        #else
        let id = hovering ? hovered : (showsFocus ? shownID : nil)
        #endif
        return id.flatMap { id in tiles.first { $0.id == id && $0.destination == nil }?.id }
    }

    var body: some View {
        #if os(tvOS)
        let tiles = movingTiles
        #else
        let tiles = tiles
        #endif
        let named = namedID
        // Read once: the closures below run for every icon at every picture
        // of the wave, and the theme is written in a preference to be parsed.
        let theme = theme
        FluxDockStrip(intensity: magnification, pointer: magnifiedPoint, magnifier: magnifier, metrics: metrics, vertical: vertical,
                      anchor: anchor, tiles: tiles, dragged: dragged, dragTranslation: dragTranslation,
                      // The strip shows the icons at once on a television asked
                      // for no movement, as the bar itself does (P5, mission 0.9.64).
                      reduceMotion: still,
                      plate: {
                          FluxDockPlate(theme: theme, accent: accent, second: second, radius: metrics.radius)
                              .overlay {
                                  if let zoneRing {
                                      RoundedRectangle(cornerRadius: metrics.radius, style: .continuous)
                                          .strokeBorder(FluxSelection.frame(zoneRing, otherwise: Color.white.opacity(0.28)), lineWidth: zoneRing ? FluxSelection.line : 1)
                                          .allowsHitTesting(false)
                                  }
                              }
                      },
                      cell: { tile, scale in cell(tile, scale: scale, theme: theme) },
                      above: { centers, scales in above(centers: centers, scales: scales, named: named) })
            .deskLayoutProbe("catalog-dock")
            .onGeometryChange(for: CGSize.self) { $0.size } action: { measurePlate?($0) }
            .animation(still ? nil : .spring(response: 0.24, dampingFraction: 0.8), value: magnification)
            .animation(still ? nil : .spring(response: 0.3, dampingFraction: 0.82), value: fan?.anchorID)
            #if os(tvOS)
            .fluxDecision(dockChoice) { _ in choosing = nil }
            .onChange(of: self.tiles.map(\.id)) { _, _ in dropMove(); choosing = nil }
            .onChange(of: interactive) { _, enabled in if !enabled { dropMove() } }
            .onDisappear { dropMove(); choosing = nil }
            .animation(still ? nil : .easeOut(duration: 0.16), value: moveTarget)
            // The icons slide as the selection moves along the bar.
            .animation(still ? nil : .spring(response: 0.28, dampingFraction: 0.82), value: focusIndex)
            .padding(growthInsets)
            #else
            // Under the keyboard the wave slides from one icon to the next;
            // under the pointer it follows the hand, picture by picture.
            .animation(still || hovering ? nil : .spring(response: 0.28, dampingFraction: 0.82), value: keyboardIndex)
            .coordinateSpace(name: "flux-dock")
            // The menu belongs to the plate; the transparent room around it
            // must leave a secondary click to the screen underneath.
            .contextMenu { menu }
            .padding(growthInsets)
            .onContinuousHover(coordinateSpace: .local) { phase in
                switch phase {
                case .active(let location): track(location)
                case .ended: hovering = false; report(nil)
                }
            }
            #endif
            .accessibilityElement(children: .contain)
            .accessibilityLabel("Barre des destinations")
            #if os(tvOS) && FLUX_CATALOG_UI_TESTING
            // What the bar draws, for a flow that compares it with the focus
            // of the system: the icon drawn as selected, and whether it grows.
            .background(alignment: .topLeading) {
                Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
                    .accessibilityElement().accessibilityLabel("Dock dessiné")
                    .accessibilityIdentifier(hero == nil ? "flux-dock-drawn" : "flux-home-dock-drawn")
                    .accessibilityValue("\(shownID ?? "-") \(magnification > 0 ? "agrandi" : "plat")")
            }
            #endif
            #if FLUX_CATALOG_UI_TESTING && !os(tvOS)
            .onAppear {
                // A capture has no pointer: place one on the requested icon.
                if let index = UserDefaults.standard.object(forKey: "fluxiptv.fixture.dockPointer") as? Int {
                    fixturePointer = index; hovering = true
                }
            }
            // The bar is laid out again once the window is measured.
            .onChange(of: tiles.map(\.id), initial: true) { _, _ in
                if let index = fixturePointer, tiles.indices.contains(index), hovering { report(tiles[index]) }
            }
            #endif
    }

    #if !os(tvOS)
    /// The pointer starts the effect on the plate and keeps it while it stays
    /// over the enlarged icons, which reach past the plate.
    private func track(_ location: CGPoint) {
        let insets = growthInsets
        let pad = Double(metrics.platePadding)
        let along = Double(vertical ? location.y - insets.top : location.x - insets.leading) - pad
        let cross = Double(vertical ? location.x - insets.leading : location.y - insets.top)
        let thickness = Double(vertical ? metrics.cell.width : metrics.cell.height) + pad * 2
        let onPlate = cross >= 0 && cross <= thickness && along >= -pad && along <= magnifier.length + pad
        guard hovering || onPlate else { return }
        pointer = along
        if !hovering { hovering = true }
        report(magnifier.index(at: along).flatMap { tiles.indices.contains($0) ? tiles[$0] : nil })
    }

    private func report(_ tile: DockTile?) {
        guard tile?.id != hovered else { return }
        hovered = tile?.id
        hover?(tile)
    }
    #endif

    /// `scale`: what the magnifier gives the icon, drawn here on a
    /// television (`FluxDockStrip.cellsDrawTheirScale`).
    @ViewBuilder private func cell(_ tile: DockTile, scale: Double, theme: FluxDockTheme) -> some View {
        if interactive {
            interactiveCell(tile, scale: scale, theme: theme)
        } else {
            FluxDockCell(tile: tile, selected: tile.destination.map(selection.contains) ?? false, focused: false,
                         theme: theme, position: placement, metrics: metrics, look: look)
                .accessibilityHidden(true)
        }
    }

    private func interactiveCell(_ tile: DockTile, scale: Double, theme: FluxDockTheme) -> some View {
        let id = tile.id
        let focused = showsFocus && shownID == id
        let open = fan?.anchorID == id
        return FluxHoldButton(hold: hold(on: tile), action: {
            #if os(tvOS)
            if let dragged {
                if dragged == id { finishMoving(save: true) }
                return
            }
            #endif
            guard !suppressActivation else { return }
            activate(tile.entry)
        }, holdLabel: tile.holdTitle == nil ? "Déplacer dans le dock" : "Déplacer ou gérer", holdHint: tile.holdHint) {
            FluxDockCell(tile: tile, selected: tile.destination.map(selection.contains) ?? open, focused: focused,
                         theme: theme, position: placement, metrics: metrics, look: look)
                #if os(tvOS)
                // What is drawn grows, not the button: tvOS finds the
                // neighbours of an icon by the frames of the buttons, and the
                // larger loupe of the 0.9.4 reached the rows of the screen
                // above the bar and the row of the home screen above it.
                .scaleEffect(scale, anchor: anchor)
                .background(DeskFocusReport { now in
                    FluxFocusLedger.shared.report(id, focused: now)
                    heard(id, focused: now)
                })
                #endif
        }
        .buttonStyle(FluxBareButtonStyle())
        #if os(tvOS)
        // The tile owns the visual feedback.
        .focusEffectDisabled()
        .focused(systemFocus, equals: id)
        .disabled(dragged.map { $0 != id } ?? false)
        .onMoveCommand(perform: dragged == id ? moveIcon : nil)
        .onExitCommand(perform: dragged == id ? { finishMoving(save: false) } : nil)
        .fluxPointerTarget(id, systemFocus)
        #else
        .focusable().focused(systemFocus, equals: id).focusEffectDisabled()
        #endif
        .id(id)
        #if !os(tvOS)
        // On a television the selected icon is the magnified one already.
        .scaleEffect(focused && !reduceMotion ? (metrics.hero ? 1.06 : 1.12) : 1, anchor: anchor)
        .animation(still ? nil : .spring(response: 0.25, dampingFraction: 0.85), value: focused)
        #endif
        .accessibilityLabel(LocalizedStringKey(tile.full))
        .accessibilityValue(tile.destination.map(selection.contains) == true ? "Sélectionné" : open ? "Ouvert" : "")
        .accessibilityIdentifier("navigation-\(id)")
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "navigation-\(id)").allowsHitTesting(false))
        #elseif os(macOS) && FLUX_CATALOG_UI_TESTING
        .background(CatalogDetailControlFrameProbe(identifier: "navigation-\(id)").allowsHitTesting(false))
        #endif
        #if !os(tvOS)
        .help(tile.destination == nil ? "" : LocalizedStringKey(tile.full))
        .simultaneousGesture(reorderGesture(tile))
        .contextMenu { tileMenu(tile); menu }
        #endif
    }

    /// Destinations move directly. Keep title and folder actions alongside
    /// Move in the same menu. Releasing OK must never open the item.
    private func hold(on tile: DockTile) -> (() -> Void)? {
        #if os(tvOS)
        // Keep the hold recognizer on the very same button when a folder
        // opens. Replacing the button while closing its fan loses tvOS focus.
        guard tiles.count > 1 || tile.holdTitle != nil else { return nil }
        return {
            // OK held again on the icon that moves keeps its new place.
            if dragged == tile.id { finishMoving(save: true); return }
            guard interactive, fan == nil, dragged == nil else { return }
            if tile.holdTitle != nil, manage != nil { choosing = tile }
            else { startMoving(tile) }
        }
        #else
        return nil
        #endif
    }

    #if os(tvOS)
    private var dockChoice: FluxDecision? {
        guard let tile = choosing, let action = tile.holdTitle else { return nil }
        return FluxDecision(id: "dock-icon", title: tile.full, choices: [
            .init("move", InterfaceLanguage.text("Déplacer dans le dock")) { startMoving(tile) },
            .init("manage", InterfaceLanguage.text(action)) { manage?(tile.entry) },
            .init("cancel", InterfaceLanguage.text("Annuler"), role: .cancel)
        ])
    }

    /// The focus stays on the same button throughout the move. Preview only
    /// its new slot, leaving the saved order and the actual lists unchanged.
    private var movingTiles: [DockTile] {
        guard let dragged, let start = tiles.firstIndex(where: { $0.id == dragged }),
              tiles.indices.contains(moveTarget), start != moveTarget else { return tiles }
        var preview = tiles
        let tile = preview.remove(at: start)
        preview.insert(tile, at: moveTarget)
        return preview
    }

    private func startMoving(_ tile: DockTile) {
        guard let index = tiles.firstIndex(where: { $0.id == tile.id }), fan == nil else { return }
        moveTarget = index
        dragged = tile.id
        FluxDockMove.shared.begin(tile.id, step: { moveIcon($0) }, end: { finishMoving(save: $0) })
        systemFocus.wrappedValue = tile.id
    }

    private func moveIcon(_ direction: MoveCommandDirection) {
        guard let dragged, !tiles.isEmpty else { return }
        switch (vertical, direction) {
        case (false, .left), (true, .up): moveTarget = max(0, moveTarget - 1)
        case (false, .right), (true, .down): moveTarget = min(tiles.count - 1, moveTarget + 1)
        default: return
        }
        systemFocus.wrappedValue = dragged
    }

    private func finishMoving(save: Bool) {
        guard let id = dragged else { return }
        let preview = movingTiles
        dragged = nil
        FluxDockMove.shared.ended(id)
        if save, preview.map(\.id) != tiles.map(\.id) {
            storedSlots = DockArrangement.tvSlots(preview.map(\.entry), original: tiles.map(\.entry), preserving: storedSlots)
            storedOrder = FluxDockItem.stored(preview.compactMap(\.destination))
        }
        // The icon kept the remote throughout (`FluxDockMove`). A notice
        // that ends the move keeps the remote it took.
    }
    /// The move ends without a choice: the bar changed, or went away.
    private func dropMove() {
        if let dragged { FluxDockMove.shared.ended(dragged) }
        dragged = nil
    }
    #endif

    /// What stands above the icons: the name of the one being pointed at,
    /// or the titles of the open folder.
    @ViewBuilder private func above(centers: [CGFloat], scales: [Double], named: String?) -> some View {
        let size = metrics.cell
        #if os(tvOS)
        if dragged != nil, let first = centers.first, let last = centers.last {
            HStack(spacing: Desk.tv(12)) {
                Image(systemName: vertical ? "arrow.up.arrow.down" : "arrow.left.arrow.right")
                Text(verbatim: "\(moveTarget + 1) / \(tiles.count)").monospacedDigit()
                Text("OK pour enregistrer · Retour pour annuler")
            }
            .font(Desk.font(.caption, .semibold))
            .foregroundStyle(.white)
            .padding(.horizontal, Desk.tv(20)).padding(.vertical, Desk.tv(10))
            .background(Color.black.opacity(0.94), in: Capsule())
            .fixedSize()
            .accessibilityElement(children: .combine)
            .accessibilityIdentifier("dock-moving")
            .modifier(FluxDockAnchored(placement: placement, along: (first + last) / 2, rise: Desk.tv(24), metrics: metrics, centred: true))
            .allowsHitTesting(false)
        }
        #endif
        if let named, let index = tiles.firstIndex(where: { $0.id == named }), centers.indices.contains(index) {
            let rise = (vertical ? size.width : size.height) * CGFloat(scales[index] - 1) + metrics.label * 1.1
            FluxDockBubble(text: tiles[index].full, metrics: metrics)
                .accessibilityIdentifier("flux-dock-bubble")
                .fixedSize()
                .modifier(FluxDockAnchored(placement: placement, along: centers[index], rise: rise, metrics: metrics, centred: true))
                .allowsHitTesting(false)
                .transition(.opacity)
                .id("bubble-\(named)")
        }
        if let fan, let index = tiles.firstIndex(where: { $0.id == fan.anchorID }), centers.indices.contains(index) {
            #if os(tvOS)
            let tell: (String, Bool) -> Void = { heard($0, focused: $1) }
            #else
            let tell: (String, Bool) -> Void = { _, _ in }
            #endif
            FluxDockFanView(fan: fan, metrics: metrics, placement: placement, accent: accent,
                            focusedID: showsFocus ? shownID : nil, systemFocus: systemFocus,
                            open: { openFanRow?($0) }, manage: { manageFanRow?($0) }, openList: { openFanList?() }, focusRow: { focusFanRow?($0) }, close: { closeFan?() }, heard: tell)
                .fixedSize()
                .modifier(FluxDockAnchored(placement: placement, along: centers[index], rise: metrics.fanClearance + (vertical ? size.width : size.height) * CGFloat(max(0, scales[index] - 1)), metrics: metrics, centred: false))
                // It unfolds from its icon and folds back onto it, as the
                // fan of a stack of the Dock does.
                .transition(still ? .opacity : .fluxFan)
                .id("fan-\(fan.anchorID)")
        }
    }

    #if !os(tvOS)
    /// The icons that this one may be dragged among: the destinations, or
    /// the shortcuts of its section.
    private func run(of index: Int) -> Range<Int>? {
        func section(_ i: Int) -> String? {
            if case .shortcut(_, let section) = tiles[i].entry { return section }
            return nil
        }
        guard tiles.indices.contains(index) else { return nil }
        if tiles[index].destination != nil { return 0..<tiles.prefix { $0.destination != nil }.count }
        guard let own = section(index) else { return nil }
        var lower = index, upper = index + 1
        while lower > 0, section(lower - 1) == own { lower -= 1 }
        while upper < tiles.count, section(upper) == own { upper += 1 }
        return lower..<upper
    }

    private func reorderGesture(_ tile: DockTile) -> some Gesture {
        DragGesture(minimumDistance: 12, coordinateSpace: .named("flux-dock"))
            .onChanged { value in
                guard let current = tiles.firstIndex(where: { $0.id == tile.id }), let range = run(of: current) else { return }
                if dragged != tile.id {
                    dragged = tile.id; dragStartIndex = current; suppressActivation = true; hovering = false
                }
                let translation = Double(vertical ? value.translation.height : value.translation.width)
                let wanted = Double(dragStartIndex) + translation / magnifier.pitch
                let target = max(range.lowerBound, min(range.upperBound - 1, Int(wanted.rounded())))
                if target != current {
                    switch tile.entry {
                    case .destination(let item):
                        storedOrder = FluxDockItem.stored(FluxDockItem.moving(item, to: target, in: tiles.compactMap(\.destination)))
                    case .shortcut(let shortcut, let section):
                        reorder?(shortcut, section, target - range.lowerBound)
                    case .resume, .recent, .stack, .folder, .more: break
                    }
                }
                // The icon stays under the pointer while its slot changes.
                dragTranslation = translation - (magnifier.start(target) - magnifier.start(dragStartIndex))
            }
            .onEnded { _ in
                guard dragged != nil else { return }
                withAnimation(reduceMotion ? nil : .spring(response: 0.28, dampingFraction: 0.82)) {
                    dragged = nil; dragTranslation = 0
                }
                // The button under the pointer must not fire for this release.
                Task { @MainActor in
                    try? await Task.sleep(nanoseconds: 200_000_000)
                    suppressActivation = false
                }
            }
    }

    /// What a secondary click offers on an icon, before the menu of the bar.
    @ViewBuilder private func tileMenu(_ tile: DockTile) -> some View {
        switch tile.entry {
        case .destination, .more: EmptyView()
        case .shortcut:
            Button("Ouvrir") { activate(tile.entry) }
            Button("Favoris, listes et dock…") { manage?(tile.entry) }
            Button("Retirer du dock") { remove?(tile.entry) }
            Divider()
        case .resume:
            Button("Reprendre") { activate(tile.entry) }
            Button("Garder dans le dock…") { manage?(tile.entry) }
            Divider()
        case .recent:
            Button("Ouvrir") { activate(tile.entry) }
            Button("Garder dans le dock…") { manage?(tile.entry) }
            Button("Retirer des récents") { remove?(tile.entry) }
            Divider()
        case .stack:
            Button("Ouvrir") { activate(tile.entry) }
            Button("Retirer du dock") { remove?(tile.entry) }
            Divider()
        case .folder(let sectionID):
            Button("Ouvrir") { activate(tile.entry) }
            Menu("Icône du dossier") {
                Button("Images de ses titres") { folderSymbol?(sectionID, nil) }
                Divider()
                ForEach(DockSection.symbols, id: \.self) { symbol in
                    Button { folderSymbol?(sectionID, symbol) } label: { Label(LocalizedStringKey(DockSection.symbolTitle(symbol)), systemImage: symbol) }
                }
            }
            Button("Gérer le dossier…") { manage?(tile.entry) }
            Divider()
        }
    }

    @ViewBuilder private var menu: some View {
        Picker("Position", selection: $position) {
            ForEach(FluxDockPosition.allCases) { choice in Text(LocalizedStringKey(choice.title)).tag(choice) }
        }
        Picker("Thème", selection: themeChoice) {
            ForEach(FluxDockTheme.Family.allCases) { family in
                Section(LocalizedStringKey(family.title)) {
                    ForEach(family.themes) { choice in Text(LocalizedStringKey(choice.title)).tag(choice) }
                }
            }
        }
        Picker("Agrandissement", selection: $zoom) {
            ForEach(FluxDockZoom.allCases) { choice in Text(LocalizedStringKey(choice.title)).tag(choice) }
        }
        Picker("Icône sélectionnée", selection: $look) {
            ForEach(FluxDockSelectionLook.allCases) { choice in Text(LocalizedStringKey(choice.title)).tag(choice) }
        }
        Divider()
        Button("Réglages du dock…", action: openSettings)
    }
    #endif
}

/// Places a view beside the bar, away from the edge that holds it, at the
/// icon whose middle along the bar is `along`. Centred on that icon, or
/// with its last edge on the icon's: the titles of a folder then have the
/// whole window before them for their names.
private struct FluxDockAnchored: ViewModifier {
    let placement: FluxDockPosition
    let along: CGFloat
    let rise: CGFloat
    let metrics: FluxDockMetrics
    let centred: Bool

    func body(content: Content) -> some View {
        let pad = metrics.platePadding, size = metrics.cell
        let alignment: Alignment
        let point: CGPoint
        switch placement {
        case .bottom:
            alignment = centred ? .bottom : .bottomTrailing
            point = CGPoint(x: along + (centred ? 0 : size.width / 2), y: pad - rise)
        case .top:
            alignment = centred ? .top : .topTrailing
            point = CGPoint(x: along + (centred ? 0 : size.width / 2), y: pad + size.height + rise)
        case .leading:
            alignment = centred ? .leading : .bottomLeading
            point = CGPoint(x: pad + size.width + rise, y: along + (centred ? 0 : size.height / 2))
        case .trailing:
            alignment = centred ? .trailing : .bottomTrailing
            point = CGPoint(x: pad - rise, y: along + (centred ? 0 : size.height / 2))
        }
        // A point of no size: what it carries reaches past the bar without
        // changing the room that the bar takes.
        return Color.clear.frame(width: 0, height: 0)
            .overlay(alignment: alignment) { content }
            .offset(x: point.x, y: point.y)
    }
}

/// The whole name of an icon, above it.
private struct FluxDockBubble: View {
    let text: String
    let metrics: FluxDockMetrics

    var body: some View {
        Text(LocalizedStringKey(text)).font(.system(size: metrics.label, weight: .semibold)).lineLimit(1)
            .foregroundStyle(.white)
            .padding(.horizontal, metrics.label * 0.8).padding(.vertical, metrics.label * 0.38)
            .background(Color(red: 0.06, green: 0.065, blue: 0.08).opacity(0.92), in: Capsule())
            .overlay(Capsule().strokeBorder(.white.opacity(0.22), lineWidth: 1))
            .shadow(color: .black.opacity(0.45), radius: 8, y: 4)
            .frame(maxWidth: metrics.label * 28)
    }
}

/// Whether an open folder is still closed on its icon: its titles start
/// there and return there. The transition of the fan sets it, and each
/// title reads it to unfold in its turn.
private struct FluxFanFoldedKey: EnvironmentKey { static let defaultValue = false }
private extension EnvironmentValues {
    var fluxFanFolded: Bool {
        get { self[FluxFanFoldedKey.self] }
        set { self[FluxFanFoldedKey.self] = newValue }
    }
}
private struct FluxFanFold: ViewModifier {
    let folded: Bool
    func body(content: Content) -> some View { content.environment(\.fluxFanFolded, folded) }
}
private extension AnyTransition {
    /// The fan of a stack: folded on its icon when it comes and when it goes.
    static var fluxFan: AnyTransition { .modifier(active: FluxFanFold(folded: true), identity: FluxFanFold(folded: false)) }
}

/// The titles of an open folder: one above the other from the bar, each
/// with its name beside it, on a slight curve, as the fan of a stack.
private struct FluxDockFanView: View {
    let fan: DockFan
    let metrics: FluxDockMetrics
    let placement: FluxDockPosition
    let accent: Color
    let focusedID: String?
    let systemFocus: FocusState<String?>.Binding
    let open: (DockFanRow) -> Void
    let manage: (DockFanRow) -> Void
    let openList: () -> Void
    let focusRow: (String) -> Void
    let close: () -> Void
    /// A title has taken the remote of a television, or let it go: the
    /// bar keeps the icon of its folder magnified meanwhile.
    var heard: (String, Bool) -> Void = { _, _ in }
    @Environment(\.fluxFanFolded) private var folded

    private var side: CGFloat { metrics.fanSide }
    /// The names stand on the side where the window is: before the icons,
    /// except beside a bar on the leading edge.
    private var namesFirst: Bool { placement != .leading }
    /// Rows rise from a bar at the bottom or on a side, and hang from one at the top.
    private var rises: Bool { placement.outward != .up }
    private var curved: Bool { !placement.isVertical }

    var body: some View {
        let count = fan.rows.count + 1
        VStack(alignment: namesFirst ? .trailing : .leading, spacing: metrics.fanGap) {
            ForEach(0..<count, id: \.self) { slot in
                // The nearest to the bar is the first of the list.
                let index = rises ? count - 1 - slot : slot
                Group {
                    if index < fan.rows.count { row(fan.rows[index]) } else { listRow }
                }
                // Folded, every title lies on the icon of the folder,
                // small and straight; it leaves it in its turn, the
                // nearest first, and returns the farthest first.
                .offset(x: folded ? 0 : curve(index))

                .scaleEffect(folded ? 0.34 : 1, anchor: namesFirst ? .trailing : .leading)
                .offset(folded ? home(index) : .zero)
                // Never quite invisible: what cannot be seen at all cannot
                // take the remote of a television either.
                .opacity(folded ? 0.02 : 1)
                .animation(.spring(response: 0.36, dampingFraction: 0.74)
                    .delay(Double(folded ? count - 1 - index : index) * (folded ? 0.014 : 0.03)), value: folded)
            }
        }
        #if os(tvOS)
        .focusSection()
        #endif
        .accessibilityElement(children: .contain)
        .accessibilityLabel(LocalizedStringKey(fan.title))
        .accessibilityIdentifier("dock-fan")
    }

    /// Each row leans a little further than the one under it.
    private func curve(_ index: Int) -> CGFloat {
        curved ? min(side * 0.55, CGFloat(index * index) * side * 0.026) : 0
    }

    /// From its place back to the icon of the folder: down a bar at the
    /// bottom, up to one at the top, and towards a bar on a side.
    private func home(_ index: Int) -> CGSize {
        let pitch = side + metrics.fanGap
        let back = CGFloat(index) * pitch + side * 0.75
        switch placement {
        case .top: return CGSize(width: 0, height: -back)
        case .leading: return CGSize(width: -side, height: CGFloat(index) * pitch)
        case .trailing: return CGSize(width: side, height: CGFloat(index) * pitch)
        case .bottom: return CGSize(width: 0, height: back)
        }
    }

    @ViewBuilder private func row(_ row: DockFanRow) -> some View {
        if row.shortcut != nil {
            #if os(tvOS)
            rowButton(row).simultaneousGesture(LongPressGesture(minimumDuration: 0.65).onEnded { _ in manage(row) })
            #else
            rowButton(row).contextMenu { Button("Favoris, listes et dock") { manage(row) } }
                .onKeyPress(.delete) { manage(row); return .handled }
            #endif
        } else { rowButton(row) }
    }

    private func rowButton(_ row: DockFanRow) -> some View {
        line(id: row.id, name: row.name, action: { open(row) }) {
            switch row.kind {
            case .title(let shortcut, let item):
                FluxDockArt(item: item, kind: shortcut.kind, badge: shortcut.badge, progress: nil,
                            side: side, radius: metrics.tileRadius * 0.9, focused: false)
            case .folder(_, _, _, let symbol, let covers):
                // A folder in the folder: its icon, or the first of its titles.
                ZStack {
                    RoundedRectangle(cornerRadius: metrics.tileRadius * 0.9, style: .continuous)
                        .fill(LinearGradient(colors: [FluxDockItem.favorites.tint.opacity(0.95), FluxDockItem.favorites.tint.opacity(0.62)],
                                             startPoint: .top, endPoint: .bottom))
                    if let cover = covers.first, symbol == nil {
                        FluxDockArt(item: cover, kind: cover.kind, badge: nil, progress: nil,
                                    side: side * 0.62, radius: metrics.tileRadius * 0.5, focused: false)
                    } else {
                        Image(systemName: symbol ?? "folder.fill").font(.system(size: side * 0.46, weight: .medium))
                            .symbolRenderingMode(.hierarchical).foregroundStyle(.white.opacity(0.96))
                    }
                }
                .frame(width: side, height: side)
                .overlay(alignment: .bottomTrailing) {
                    Image(systemName: "chevron.right.circle.fill").font(.system(size: side * 0.3, weight: .bold))
                        .symbolRenderingMode(.palette).foregroundStyle(.black, .white)
                        .offset(x: side * 0.1, y: side * 0.08)
                }
            case .up:
                Image(systemName: "chevron.backward").font(.system(size: side * 0.42, weight: .bold))
                    .foregroundStyle(.white).frame(width: side, height: side)
                    .background(.white.opacity(0.14), in: RoundedRectangle(cornerRadius: metrics.tileRadius * 0.9, style: .continuous))
            }
        }
    }

    private var listRow: some View {
        line(id: DockEntry.fanAllID,
             name: fan.listTitle ?? (fan.more > 0 ? InterfaceLanguage.format("Tout afficher · %lld de plus", fan.more)
                                     : fan.rows.isEmpty ? "Liste vide · l’ouvrir" : "Ouvrir la liste"),
             action: openList) {
            Image(systemName: fan.lastSymbol).font(.system(size: side * 0.5, weight: .medium))
                .symbolRenderingMode(.hierarchical).foregroundStyle(.white)
                .frame(width: side, height: side)
                .background(.white.opacity(0.14), in: RoundedRectangle(cornerRadius: metrics.tileRadius * 0.9, style: .continuous))
        }
    }

    private func line<Art: View>(id: String, name: String, action: @escaping () -> Void,
                                 @ViewBuilder art: () -> Art) -> some View {
        let picture = art()
        let gap = metrics.label * 0.6
        return Button(action: action) {
            FluxFocused(id: id, logical: focusedID == id) { focused in
                // The control is the picture alone, as wide as an icon of
                // the bar and right above the folder: Down from the first
                // title then leads a remote to that folder and to no
                // other icon. Its name is drawn beside it.
                picture.frame(width: metrics.cell.width, height: side)
                    .overlay {
                        RoundedRectangle(cornerRadius: metrics.tileRadius, style: .continuous)
                            .strokeBorder(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line)
                            .padding(.horizontal, (metrics.cell.width - side) / 2 - 4).padding(.vertical, -4)
                            .allowsHitTesting(false)
                    }
                    .overlay(alignment: namesFirst ? .leading : .trailing) {
                        label(name, focused: focused).fixedSize(horizontal: true, vertical: true)
                            .alignmentGuide(namesFirst ? .leading : .trailing) { size in
                                namesFirst ? size[.trailing] + gap : size[.leading] - gap
                            }
                    }
                    .scaleEffect(focused ? 1.05 : 1, anchor: namesFirst ? .trailing : .leading)
                    #if os(tvOS)
                    .background(DeskFocusReport { heard(id, $0) })
                    #endif
            }
        }
        .buttonStyle(FluxBareButtonStyle())
        #if os(tvOS)
        .focused(systemFocus, equals: id)
        .fluxPointerTarget(id, systemFocus)
        .onMoveCommand { direction in
            guard FluxPointerState.shared.movesSelection, let index = fan.ids.firstIndex(of: id),
                  direction == .up || direction == .down else { return }
            let away = rises ? direction == .up : direction == .down
            let next = index + (away ? 1 : -1)
            if fan.ids.indices.contains(next) { focusRow(fan.ids[next]) }
            else if next < 0 { close() }
        }
        #else
        .focusable().focused(systemFocus, equals: id).focusEffectDisabled()
        .onChange(of: focusedID == id, initial: true) { _, selected in
            // The keyboard can select a folder's first row before its button
            // joins the window. Request native focus from the mounted row.
            if selected, systemFocus.wrappedValue != id { systemFocus.wrappedValue = id }
        }
        #endif
        .id(id)
        .accessibilityLabel(LocalizedStringKey(name))
        .accessibilityIdentifier(id)
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: id).allowsHitTesting(false))
        #endif
    }

    private func label(_ name: String, focused: Bool) -> some View {
        Text(LocalizedStringKey(name)).font(.system(size: metrics.label, weight: .semibold)).lineLimit(1)
            .foregroundStyle(FluxSelection.ink(focused, otherwise: Color.white))
            .padding(.horizontal, metrics.label * 0.8).padding(.vertical, metrics.label * 0.42)
            .background(FluxSelection.fill(focused, otherwise: Color(red: 0.06, green: 0.065, blue: 0.08).opacity(0.90)), in: Capsule())
            .overlay(Capsule().strokeBorder(.white.opacity(focused ? 0 : 0.22), lineWidth: 1))
            .shadow(color: .black.opacity(0.45), radius: 8, y: 4)
            .frame(idealWidth: nil, maxWidth: metrics.label * 21, alignment: namesFirst ? .trailing : .leading)
    }
}

/// Lays the icons out by hand so that the pointer drives their size on every
/// frame, while slot changes and the entry of the effect keep their animation.
private struct FluxDockStrip<Plate: View, Cell: View, Above: View>: View, Animatable {
    var intensity: Double
    let pointer: Double
    let magnifier: FluxDockMagnifier
    let metrics: FluxDockMetrics
    let vertical: Bool
    let anchor: UnitPoint
    let tiles: [DockTile]
    let dragged: String?
    let dragTranslation: Double
    let reduceMotion: Bool
    @ViewBuilder let plate: () -> Plate
    /// A cell and the scale it draws itself at (`cellsDrawTheirScale`).
    @ViewBuilder let cell: (DockTile, Double) -> Cell
    /// Drawn above the icons from where each one stands: its middle along
    /// the bar, in the coordinates of the plate, and its scale.
    @ViewBuilder let above: ([CGFloat], [Double]) -> Above

    /// On a television a cell keeps the frame of an icon at rest and draws
    /// the magnification inside it: the focus engine goes by those frames.
    /// Under a pointer the whole cell grows, so that a click on any part of
    /// a magnified icon reaches it.
    #if os(tvOS)
    static var cellsDrawTheirScale: Bool { true }
    #else
    static var cellsDrawTheirScale: Bool { false }
    #endif

    var animatableData: Double {
        get { intensity }
        set { intensity = newValue }
    }

    var body: some View {
        let layout = magnifier.layout(pointer: pointer, intensity: intensity)
        let size = metrics.cell, pad = metrics.platePadding
        let length = CGFloat(magnifier.length)
        let base = CGSize(width: (vertical ? size.width : length) + pad * 2,
                          height: (vertical ? length : size.height) + pad * 2)
        let stretch = CGFloat(layout.trailing - layout.leading)
        let centers = tiles.indices.map { pad + CGFloat(magnifier.center($0) + layout.offsets[$0]) }
        ZStack(alignment: .topLeading) {
            plate()
                .frame(width: base.width + (vertical ? 0 : stretch), height: base.height + (vertical ? stretch : 0))
                .offset(x: vertical ? 0 : CGFloat(layout.leading), y: vertical ? CGFloat(layout.leading) : 0)
            // A divider stands half way between the icons it parts, wherever
            // the magnification has moved them.
            ForEach(magnifier.breaks, id: \.self) { index in
                let before = magnifier.center(index - 1) + layout.offsets[index - 1] + magnifier.cell * layout.scales[index - 1] / 2
                let after = magnifier.center(index) + layout.offsets[index] - magnifier.cell * layout.scales[index] / 2
                let along = pad + CGFloat((before + after) / 2)
                let across = pad + (vertical ? size.width / 2 : metrics.tileCenter)
                Capsule().fill(.white.opacity(0.30))
                    .frame(width: vertical ? metrics.tile * 0.72 : metrics.rule, height: vertical ? metrics.rule : metrics.tile * 0.72)
                    .position(x: vertical ? across : along, y: vertical ? along : across)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
            ForEach(Array(tiles.enumerated()), id: \.element.id) { index, tile in
                let lifted = tile.id == dragged
                let shift = CGFloat(magnifier.start(index) + (lifted ? dragTranslation : layout.offsets[index]))
                let scale = lifted ? 1.1 : layout.scales[index]
                cell(tile, Self.cellsDrawTheirScale ? scale : 1)
                    .frame(width: size.width, height: size.height)
                    .scaleEffect(Self.cellsDrawTheirScale ? 1 : scale, anchor: anchor)
                    // No blur at all for the icons left in place: an
                    // invisible shadow is still drawn.
                    .shadow(color: .black.opacity(lifted ? 0.45 : 0), radius: lifted ? 10 : 0, y: lifted ? 6 : 0)
                    .offset(x: pad + (vertical ? 0 : shift), y: pad + (vertical ? shift : 0))
                    .zIndex(lifted ? 10 : layout.scales[index])
                    .animation(lifted || reduceMotion ? nil : .spring(response: 0.3, dampingFraction: 0.82), value: index)
            }
            above(centers, layout.scales).zIndex(20)
        }
        .frame(width: base.width, height: base.height, alignment: .topLeading)
    }
}

/// The plate under the icons, as the theme draws it; the studio shows it too.
struct FluxDockPlate: View {
    let theme: FluxDockTheme
    let accent: Color
    let second: Color
    var radius: CGFloat = 28

    @ViewBuilder var body: some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        switch theme {
        case .glass, .vivid:
            Color.clear.fluxGlass(radius: radius)
                .shadow(color: .black.opacity(0.30), radius: 18, x: 0, y: 10)
        case .smoked:
            Color.clear
                .background(Color(red: 0.035, green: 0.04, blue: 0.055).opacity(0.80), in: shape)
                .overlay(shape.strokeBorder(.white.opacity(0.14), lineWidth: 1).allowsHitTesting(false))
                .shadow(color: .black.opacity(0.40), radius: 18, x: 0, y: 10)
        case .neon:
            Color.clear
                .background(Color(red: 0.02, green: 0.025, blue: 0.06).opacity(0.88), in: shape)
                .overlay(shape.strokeBorder(LinearGradient(colors: [accent, second], startPoint: .topLeading, endPoint: .bottomTrailing),
                                            lineWidth: 1.6).allowsHitTesting(false))
                .shadow(color: accent.opacity(0.55), radius: 14)
        case .floating:
            Color.clear
        default:
            if let pack = theme.packName { DockPackPlate(pack: pack, radius: radius) }
            else { DockSkinPlate(theme: theme, radius: radius) }
        }
    }
}

/// The picture of a title in the bar: the logo of a channel on a plate of
/// its own, the sleeve of a film or of a series as the catalogue shows it.
struct FluxDockArt: View {
    let item: IPTVItem?
    let kind: IPTVMediaKind
    /// A season or an episode says which, in a corner.
    let badge: String?
    /// What was watched of a video left unfinished.
    let progress: Double?
    let side: CGFloat
    let radius: CGFloat
    let focused: Bool

    var body: some View {
        let tint = FluxDockItem(kind: kind).tint
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        Group {
            if kind == .live || item == nil {
                ArtworkView(url: item?.logoURL, fit: true, size: .logo) {
                    Image(systemName: FluxDockItem(kind: kind).symbol).font(.system(size: side * 0.44, weight: .medium))
                        .symbolRenderingMode(.hierarchical).foregroundStyle(.white.opacity(item == nil ? 0.5 : 0.94))
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                .padding(side * 0.13)
                .frame(width: side, height: side)
                .background(LinearGradient(colors: [tint.opacity(0.46), tint.opacity(0.16)], startPoint: .top, endPoint: .bottom), in: shape)
                .background(Color(red: 0.05, green: 0.055, blue: 0.07).opacity(0.88), in: shape)
                .overlay(shape.strokeBorder(LinearGradient(colors: [.white.opacity(0.42), tint.opacity(0.26)],
                                                           startPoint: .top, endPoint: .bottom), lineWidth: 1).allowsHitTesting(false))
                .overlay(shape.strokeBorder(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false))
            } else if let item {
                // The middle of its sleeve, as large as the other icons: a
                // whole sleeve would be half their size from a sofa.
                Color.clear.frame(width: side, height: side)
                    .overlay {
                        ArtworkView(url: item.logoURL, fit: false) {
                            Image(systemName: FluxDockItem(kind: kind).symbol).font(.system(size: side * 0.44, weight: .medium))
                                .symbolRenderingMode(.hierarchical).foregroundStyle(.white.opacity(0.94))
                                .frame(width: side, height: side)
                        }
                        .frame(width: side)
                    }
                    .background(LinearGradient(colors: [tint.opacity(0.46), tint.opacity(0.16)], startPoint: .top, endPoint: .bottom))
                    .background(Color(red: 0.05, green: 0.055, blue: 0.07).opacity(0.88))
                    .clipShape(shape)
                    .overlay(shape.strokeBorder(LinearGradient(colors: [.white.opacity(0.42), tint.opacity(0.26)],
                                                               startPoint: .top, endPoint: .bottom), lineWidth: 1).allowsHitTesting(false))
                    .overlay(shape.strokeBorder(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false))
            }
        }
        .overlay(alignment: .bottom) {
            if let progress {
                GeometryReader { geometry in
                    Capsule().fill(.black.opacity(0.62))
                        .overlay(alignment: .leading) {
                            Capsule().fill(tint).frame(width: max(geometry.size.height, geometry.size.width * min(1, max(0, progress))))
                        }
                }
                .frame(width: side * 0.78, height: max(3, side * 0.075))
                .offset(y: side * 0.035)
            }
        }
        .overlay(alignment: .topTrailing) {
            if let badge {
                Text(LocalizedStringKey(badge)).font(.system(size: max(9, side * 0.21), weight: .heavy)).lineLimit(1).fixedSize()
                    .foregroundStyle(.black)
                    .padding(.horizontal, side * 0.09).padding(.vertical, side * 0.03)
                    .background(tint, in: Capsule())
                    .overlay(Capsule().strokeBorder(.black.opacity(0.35), lineWidth: 0.8))
                    .offset(x: side * 0.10, y: -side * 0.08)
            }
        }
        .shadow(color: .black.opacity(0.35), radius: 5, y: 3)
        .accessibilityHidden(true)
    }
}

struct FluxDockCell: View {
    let tile: DockTile
    let selected: Bool
    let focused: Bool
    let theme: FluxDockTheme
    let position: FluxDockPosition
    var metrics = FluxDockMetrics(.bottom)
    var look: FluxDockSelectionLook = .defaultValue
    /// The white ring of the selection, with the look « Contour ».
    private var ringed: Bool { focused && look == .ring }

    private var tint: Color { tile.tint }
    private var tileShape: RoundedRectangle { RoundedRectangle(cornerRadius: metrics.tileRadius, style: .continuous) }

    var body: some View {
        VStack(spacing: metrics.labelSpacing) {
            focusedFace
                .modifier(DockFocusLook(look: look, focused: focused, tint: tint, side: metrics.tile, position: position))
            if theme.skinned {
                DockSkinLabel(text: tile.name, theme: theme, selected: selected, size: metrics.label,
                              shrinks: tile.destination != nil)
                    .frame(maxWidth: .infinity)
            } else {
                Text(LocalizedStringKey(tile.name))
                    .font(.system(size: metrics.label, weight: .semibold)).lineLimit(1)
                    .minimumScaleFactor(tile.destination == nil ? 1 : 0.8)
                    .truncationMode(.tail)
                    .foregroundStyle(selected && theme != .vivid ? tint : .white.opacity(0.88))
                    .shadow(color: .black.opacity(theme == .floating ? 0.8 : 0.35), radius: 3, y: 1)
                    .frame(maxWidth: .infinity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .overlay(alignment: indicatorAlignment) {
            if selected {
                if theme.skinned {
                    DockSkinIndicator(theme: theme, tint: tint, side: metrics.tile, position: position)
                        .offset(x: Desk.tv(indicatorOffset.width), y: Desk.tv(indicatorOffset.height))
                } else {
                    Capsule().fill(theme == .vivid ? Color.white : tint)
                        .frame(width: Desk.tv(position.isVertical ? 3.5 : 16),
                               height: Desk.tv(position.isVertical ? 16 : 3.5))
                        .offset(x: Desk.tv(indicatorOffset.width), y: Desk.tv(indicatorOffset.height))
                        .shadow(color: tint.opacity(theme == .neon ? 0.9 : 0), radius: theme == .neon ? 5 : 0)
                }
            }
        }
        .contentShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    @ViewBuilder private var focusedFace: some View {
        #if os(tvOS)
        if look == .halo {
            face.focusEffectDisabled()
        } else {
            face.fluxFocusLift(focused, in: tileShape, grow: 1, angle: 8, shift: 5)
        }
        #else
        face
        #endif
    }

    private var indicatorAlignment: Alignment {
        switch position {
        case .bottom: .bottom
        case .top: .top
        case .leading: .leading
        case .trailing: .trailing
        }
    }
    private var indicatorOffset: CGSize {
        switch position {
        case .bottom: CGSize(width: 0, height: 6.5)
        case .top: CGSize(width: 0, height: -6.5)
        case .leading: CGSize(width: -6.5, height: 0)
        case .trailing: CGSize(width: 6.5, height: 0)
        }
    }

    @ViewBuilder private var face: some View {
        switch tile.face {
        case .destination(let item): destination(item)
        case .title(let item, let kind, let badge, let progress):
            if theme.skinned {
                FluxDockArt(item: item, kind: kind, badge: badge, progress: progress,
                            side: metrics.tile, radius: DockSkin.radius(theme, side: metrics.tile), focused: ringed)
                    .modifier(DockSkinArtLook(theme: theme, side: metrics.tile))
            } else {
                FluxDockArt(item: item, kind: kind, badge: badge, progress: progress,
                            side: metrics.tile, radius: metrics.tileRadius, focused: ringed)
            }
        case .folder(let covers, let count, let symbol):
            if theme.skinned { skinnedFolder(covers, count: count, symbol: symbol) } else { folder(covers, count: count, symbol: symbol) }
        }
    }

    /// The folder of a skin, its count in the same corner.
    private func skinnedFolder(_ covers: [IPTVItem], count: Int, symbol: String) -> some View {
        let side = metrics.tile
        let radius = DockSkin.radius(theme, side: side)
        return DockSkinFolder(theme: theme, selected: selected, focused: ringed, side: side, glyph: metrics.glyph,
                              symbol: symbol, empty: covers.isEmpty) {
            let shown = Array(covers.prefix(3))
            ForEach(Array(shown.enumerated().reversed()), id: \.element.id) { index, item in
                let depth = CGFloat(index)
                FluxDockArt(item: item, kind: item.kind, badge: nil, progress: nil,
                            side: side * 0.66, radius: radius * 0.55, focused: false)
                    .modifier(DockSkinArtLook(theme: theme, side: side * 0.66))
                    .scaleEffect(1 - depth * 0.10)
                    .offset(x: (depth - CGFloat(shown.count - 1) / 2) * side * 0.17, y: -depth * side * 0.035)
                    .opacity(1 - Double(depth) * 0.16)
            }
        }
        .overlay(alignment: .topTrailing) {
            if count > 0 {
                Text("\(count)").font(.system(size: max(9, side * 0.20), weight: .heavy)).monospacedDigit().lineLimit(1).fixedSize()
                    .foregroundStyle(.black)
                    .padding(.horizontal, side * 0.09).padding(.vertical, side * 0.03)
                    .background(tint, in: theme.pixelated ? AnyShape(Rectangle()) : AnyShape(Capsule()))
                    .offset(x: side * 0.10, y: -side * 0.08)
            }
        }
        .accessibilityHidden(true)
    }

    /// A folder shows what it holds: its first titles, one behind the
    /// other, as a stack of the Dock does.
    private func folder(_ covers: [IPTVItem], count: Int, symbol: String) -> some View {
        let side = metrics.tile
        return ZStack {
            tintedTile
            if covers.isEmpty {
                Image(systemName: symbol).font(.system(size: metrics.glyph, weight: .medium))
                    .symbolRenderingMode(.hierarchical).foregroundStyle(.white.opacity(0.94))
            } else {
                let shown = Array(covers.prefix(3))
                ForEach(Array(shown.enumerated().reversed()), id: \.element.id) { index, item in
                    let depth = CGFloat(index)
                    FluxDockArt(item: item, kind: item.kind, badge: nil, progress: nil,
                                side: side * 0.66, radius: metrics.tileRadius * 0.55, focused: false)
                        .scaleEffect(1 - depth * 0.10)
                        .offset(x: (depth - CGFloat(shown.count - 1) / 2) * side * 0.17, y: -depth * side * 0.035)
                        .opacity(1 - Double(depth) * 0.16)
                }
            }
        }
        .frame(width: side, height: side)
        .overlay(tileShape.strokeBorder(.selectionFrame.opacity(ringed ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false))
        .overlay(alignment: .topTrailing) {
            if count > 0 {
                Text("\(count)").font(.system(size: max(9, side * 0.20), weight: .heavy)).monospacedDigit().lineLimit(1).fixedSize()
                    .foregroundStyle(.black)
                    .padding(.horizontal, side * 0.09).padding(.vertical, side * 0.03)
                    .background(tint, in: Capsule())
                    .overlay(Capsule().strokeBorder(.black.opacity(0.35), lineWidth: 0.8))
                    .offset(x: side * 0.10, y: -side * 0.08)
            }
        }
        .shadow(color: tint.opacity(0.16), radius: 6, y: 3)
        .accessibilityHidden(true)
    }

    @ViewBuilder private func destination(_ item: FluxDockItem) -> some View {
        let glyph = Image(systemName: item.symbol)
            .font(.system(size: metrics.glyph, weight: .medium)).symbolRenderingMode(.hierarchical)
            .frame(width: metrics.tile, height: metrics.tile)
        switch theme {
        case .vivid:
            glyph.foregroundStyle(.white)
                .background(LinearGradient(colors: [tint.opacity(0.98), tint.opacity(0.62)], startPoint: .top, endPoint: .bottom), in: tileShape)
                .background(Color.black.opacity(0.55), in: tileShape)
                .overlay(tileShape.strokeBorder(LinearGradient(colors: [.white.opacity(0.55), .white.opacity(0.05)],
                                                               startPoint: .top, endPoint: .bottom), lineWidth: 1).allowsHitTesting(false))
                .overlay(tileShape.strokeBorder(.selectionFrame.opacity(ringed ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false))
                .saturation(selected ? 1 : 0.82).brightness(selected ? 0.04 : -0.05)
                .shadow(color: .black.opacity(0.35), radius: 5, y: 3)
        case .neon:
            glyph.foregroundStyle(tint)
                .shadow(color: tint.opacity(selected ? 0.95 : 0.55), radius: selected ? 9 : 5)
                .background(tint.opacity(selected ? 0.18 : 0), in: tileShape)
                .overlay(tileShape.strokeBorder(FluxSelection.frame(ringed, otherwise: tint.opacity(selected ? 0.9 : 0.28)),
                                                lineWidth: ringed ? FluxSelection.line : 1.2).allowsHitTesting(false))
        case .floating:
            glyph.foregroundStyle(selected ? tint : .white.opacity(0.94))
                .fluxNavigationGlass(selected: selected, tint: tint, radius: metrics.tileRadius)
                .overlay(tileShape.strokeBorder(.selectionFrame.opacity(ringed ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false))
        case .glass, .smoked:
            glyph.foregroundStyle(.white.opacity(selected || metrics.hero ? 1 : 0.94))
                .background { tintedTile }
                .overlay(tileShape.strokeBorder(.selectionFrame.opacity(ringed ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false))
                .shadow(color: tint.opacity(metrics.hero ? 0.30 : selected ? 0.38 : 0.16),
                        radius: metrics.hero ? 16 : 6, y: metrics.hero ? 8 : 3)
        default:
            if let pack = theme.packName {
                DockPackDestination(theme: theme, pack: pack, item: item, selected: selected, focused: ringed, side: metrics.tile)
            } else {
                DockSkinDestination(item: item, theme: theme, selected: selected, focused: ringed,
                                    side: metrics.tile, glyph: metrics.glyph)
            }
        }
    }

    /// Every destination shows its colour at every size of the bar: the home
    /// screen and the compact bar under the column draw the same icons.
    private var tintedTile: some View {
        tileShape.fill(LinearGradient(colors: [tint.opacity(selected ? 0.74 : 0.52), tint.opacity(selected ? 0.36 : 0.18)],
                                      startPoint: .top, endPoint: .bottom))
            .overlay(tileShape.strokeBorder(LinearGradient(colors: [.white.opacity(selected ? 0.66 : 0.46), tint.opacity(0.28)],
                                                           startPoint: .top, endPoint: .bottom), lineWidth: 1))
    }
}

/// The selection of the dock besides its ring: a halo of the colour of the
/// icon, or the icon lifted over its shadow, away from the edge of the bar.
private struct DockFocusLook: ViewModifier {
    let look: FluxDockSelectionLook
    let focused: Bool
    let tint: Color
    let side: CGFloat
    let position: FluxDockPosition

    func body(content: Content) -> some View {
        switch look {
        case .ring:
            content
        case .halo:
            content.background {
                if focused {
                    Circle()
                        .fill(RadialGradient(stops: [.init(color: tint.opacity(0.85), location: 0.52),
                                                     .init(color: tint.opacity(0.35), location: 0.75),
                                                     .init(color: .clear, location: 1)],
                                             center: .center, startRadius: 0, endRadius: side * 0.76))
                        .frame(width: side * 1.52, height: side * 1.52)
                        .allowsHitTesting(false)
                }
            }
        case .lift:
            let rise = focused ? side * 0.10 : 0
            content
                .shadow(color: .black.opacity(focused ? 0.6 : 0), radius: focused ? side * 0.12 : 0,
                        x: lift.width * -rise * 0.9, y: lift.height * -rise * 0.9)
                .offset(x: lift.width * rise, y: lift.height * rise)
        }
    }
    /// Away from the edge that holds the bar.
    private var lift: CGSize {
        switch position {
        case .bottom: CGSize(width: 0, height: -1)
        case .top: CGSize(width: 0, height: 1)
        case .leading: CGSize(width: 1, height: 0)
        case .trailing: CGSize(width: -1, height: 0)
        }
    }
}

#if os(macOS) || os(tvOS)
/// Round control at the top of a navigation column: back, home.
struct DeskHeaderButton: View {
    let symbol: String
    let title: String
    let identifier: String
    /// Selected with the keyboard or a remote.
    var focused = false
    var hold: (() -> Void)?
    let action: () -> Void
    @State private var heldAt: Date?
    @State private var hovered = false
    private var side: CGFloat { 28 * FluxDockMetrics.screenUnit }

    var body: some View {
        let button = Button {
            if let heldAt, Date().timeIntervalSince(heldAt) < 1 { return }
            action()
        } label: { Glyph(symbol: symbol, side: side, lit: hovered || focused, ringed: focused, identifier: identifier) }
        Group {
            if let hold {
                button.simultaneousGesture(LongPressGesture(minimumDuration: 0.6).onEnded { _ in heldAt = Date(); hold() })
            } else { button }
        }
        .buttonStyle(FluxBareButtonStyle())
        #if os(macOS)
        .onHover { hovered = $0 }
        .help(LocalizedStringKey(title))
        #endif
        .accessibilityLabel(LocalizedStringKey(title)).accessibilityIdentifier(identifier)
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        .background(CatalogDetailControlFrameProbe(identifier: identifier).allowsHitTesting(false))
        #endif
    }

    /// Where nothing tells this button that it is selected, the remote of a
    /// television still shows on it.
    private struct Glyph: View {
        let symbol: String
        let side: CGFloat
        let lit: Bool
        let ringed: Bool
        let identifier: String
        @Environment(\.isFocused) private var isFocused

        var body: some View {
            let on = lit || isFocused, ring = ringed || isFocused
            Image(systemName: symbol).font(.system(size: side * 0.43, weight: .bold))
                .foregroundStyle(.white.opacity(on ? 1 : 0.82))
                .frame(width: side, height: side)
                .background(.white.opacity(on ? 0.22 : 0.09), in: Circle())
                .overlay(Circle().strokeBorder(.selectionFrame.opacity(ring ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false))
                .contentShape(Circle())
                #if os(tvOS)
                .fluxFocusLift(ring, in: Circle(), grow: 1.12, angle: 6)
                #else
                .scaleEffect(ring ? 1.12 : 1)
                #endif
                #if os(tvOS)
                // A key that has just come on screen, as the one of a panel
                // that folds, is asked for the remote until it says it has it.
                .onChange(of: isFocused, initial: true) { _, now in FluxFocusLedger.shared.report(identifier, focused: now) }
                .onDisappear { FluxFocusLedger.shared.report(identifier, focused: false) }
                #endif
        }
    }
}

/// The name of a panel folded away, along its strip (0.9.12): the strip of
/// the left edge reads upward, the one of the right edge downward, as the
/// spines of books on a shelf.
struct DeskRailCaption: View {
    let title: String
    let leading: Bool

    var body: some View {
        Turned {
            // As the name at the top of the column, finer since the 0.9.18.
            Text(LocalizedStringKey(title)).font(.system(size: Desk.tv(21), weight: .semibold))
                .tracking(1.5).foregroundStyle(DeskColumnInk.title).lineLimit(1).fixedSize()
                .rotationEffect(.degrees(leading ? -90 : 90))
        }
        .accessibilityHidden(true)
    }

    /// A line turned a quarter round takes as much height as it is long.
    private struct Turned: Layout {
        func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
            let size = subviews.first?.sizeThatFits(.unspecified) ?? .zero
            return CGSize(width: size.height, height: size.width)
        }

        func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
            subviews.first?.place(at: CGPoint(x: bounds.midX, y: bounds.midY), anchor: .center, proposal: .unspecified)
        }
    }
}

/// Top of a navigation column: Back to the previous screen, the name of the
/// column, and the home screen.
struct DeskColumnHeader: View {
    let title: String
    var backTitle = "Retour"
    var back: (() -> Void)?
    var home: (() -> Void)?
    var holdBack: (() -> Void)?
    /// A panel above another screen closes; it has no screen to go back to.
    var close: (() -> Void)?
    /// The column of a section folds away to a strip along the edge (0.9.12).
    var fold: (() -> Void)?
    /// Identifier selected with the keyboard or a remote, and the native
    /// focus that follows it.
    var focusedID: String?
    /// The focus that the keys follow; on a television, the pointer of the
    /// remote gives it to them by their names.
    var systemFocus: FocusState<String?>.Binding?
    static let closeID = "desk-close"

    var body: some View {
        HStack(spacing: Desk.tv(8)) {
            if let back {
                bound(DeskHeaderButton(symbol: "chevron.backward", title: backTitle, identifier: DeskZone.backID,
                                       focused: focusedID == DeskZone.backID, hold: holdBack, action: back), id: DeskZone.backID)
            }
            if let home {
                bound(DeskHeaderButton(symbol: "house.fill", title: InterfaceLanguage.text("Accueil"), identifier: DeskZone.homeID,
                                       focused: focusedID == DeskZone.homeID, action: home), id: DeskZone.homeID)
            }
            // The name of the column, in points of a television at the size
            // of the window: 21 since the 0.9.18, as the column grew finer
            // ("barre gauche … moins epais et moins large", David, 28/11),
            // 25 before, the caption of a television.
            if !title.isEmpty {
                Text(LocalizedStringKey(title)).font(.system(size: Desk.tv(21), weight: .semibold))
                    .tracking(1.5).foregroundStyle(DeskColumnInk.title)
                    .lineLimit(1).minimumScaleFactor(0.75)
                    .padding(.leading, back == nil ? 8 : 0)
                Spacer(minLength: 0)
            }
            if let fold {
                let panel = DeskPanel.column
                bound(DeskHeaderButton(symbol: panel.symbol, title: panel.foldTitle, identifier: panel.foldID,
                                       focused: focusedID == panel.foldID, action: fold), id: panel.foldID)
            }
            if let close {
                bound(DeskHeaderButton(symbol: "xmark", title: "Fermer", identifier: Self.closeID, action: close), id: Self.closeID)
            }
        }
        .padding(.top, 1)
    }

    @ViewBuilder private func bound<V: View>(_ view: V, id: String) -> some View {
        if let systemFocus {
            #if os(tvOS)
            view.focused(systemFocus, equals: id).fluxPointerTarget(id, systemFocus).id(id)
            #else
            view.focusable().focused(systemFocus, equals: id).focusEffectDisabled().id(id)
            #endif
        } else { view }
    }
}
#endif
