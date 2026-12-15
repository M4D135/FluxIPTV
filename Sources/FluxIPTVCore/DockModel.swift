import Foundation

/// Edge of the window that carries the destination bar. The four positions
/// only (David, 6/12): top, bottom, left, right, everywhere.
public enum FluxDockPosition: String, CaseIterable, Identifiable, Sendable {
    case bottom, top, leading, trailing
    public static let storageKey = "fluxiptv.dock.position.v1"
    public static let defaultValue: Self = .bottom
    public var id: String { rawValue }
    public var isVertical: Bool { self == .leading || self == .trailing }
    public var title: String {
        switch self {
        case .bottom: "En bas"
        case .top: "En haut"
        case .leading: "À gauche"
        case .trailing: "À droite"
        }
    }
    /// Direction that leaves the bar toward the screen it serves.
    public var inward: RemoteAction {
        switch self {
        case .bottom: .up
        case .top: .down
        case .leading: .right
        case .trailing: .left
        }
    }
    /// Direction that reaches the bar from the matching edge of the screen.
    public var outward: RemoteAction {
        switch self {
        case .bottom: .down
        case .top: .up
        case .leading: .left
        case .trailing: .right
        }
    }
    /// Transparent migration of the positions that no longer exist: the
    /// compact bar under the navigation column is read as the bottom bar, and
    /// the bar above the column as the top bar. The saved preference is
    /// rewritten once, so nothing is asked of the user (« corner » et
    /// « aboveColumn » migrés, David 6/12).
    public static func migrate(_ defaults: UserDefaults = .standard) {
        guard let raw = defaults.string(forKey: storageKey), Self(rawValue: raw) == nil else { return }
        let migrated: Self = raw == "corner" ? .bottom : raw == "aboveColumn" ? .top : defaultValue
        defaults.set(migrated.rawValue, forKey: storageKey)
    }
}

/// Keep the same preference key so an explicit visibility choice survives an update.
public enum FluxDockVisibility {
    public static let storageKey = "fluxiptv.dock.shown.v2"
    #if os(macOS) || os(tvOS)
    public static let defaultValue = true
    #else
    public static let defaultValue = false
    #endif
}

/// The look of the plate and of its icons. Those of other systems and other
/// years are drawn for the app, after the manner of their time: no icon, no
/// name and no mark of a system is borrowed.
public enum FluxDockTheme: String, CaseIterable, Identifiable, Sendable {
    case glass, vivid, smoked, neon, floating
    case tactile, pebbles, frost
    case gel, hills
    case bevel, eightColor, fourColor, greenDesk, phosphor
    case neon90, nightGlass, artDeco, amber, ceramic
    public static let storageKey = "fluxiptv.dock.theme.v1"
    public static let defaultValue: Self = .glass
    public var id: String { rawValue }

    public enum Family: String, CaseIterable, Identifiable, Sendable {
        case flux, today, millennium, retro, illustrated
        public var id: String { rawValue }
        public var title: String {
            switch self {
            case .flux: "Flux"
            case .today: "Téléphones et bureaux d’aujourd’hui"
            case .millennium: "Années 2000"
            case .retro: "Rétro"
            case .illustrated: "Illustrés"
            }
        }
        public var themes: [FluxDockTheme] { FluxDockTheme.allCases.filter { $0.family == self } }
    }
    public var family: Family {
        switch self {
        case .glass, .vivid, .smoked, .neon, .floating: .flux
        case .tactile, .pebbles, .frost: .today
        case .gel, .hills: .millennium
        case .bevel, .eightColor, .fourColor, .greenDesk, .phosphor: .retro
        case .neon90, .nightGlass, .artDeco, .amber, .ceramic: .illustrated
        }
    }
    /// Drawn in square pixels, as the screens of their years were.
    public var pixelated: Bool { family == .retro }

    public var title: String {
        switch self {
        case .glass: "Verre"
        case .vivid: "Couleurs"
        case .smoked: "Fumé"
        case .neon: "Néon"
        case .floating: "Sans fond"
        case .tactile: "Tactile"
        case .pebbles: "Galets"
        case .frost: "Givre"
        case .gel: "Gélule"
        case .hills: "Collines"
        case .bevel: "Biseaux"
        case .eightColor: "Huit couleurs"
        case .fourColor: "Quatre couleurs"
        case .greenDesk: "Bureau vert"
        case .phosphor: "Phosphore"
        case .neon90: "Néon 90"
        case .nightGlass: "Verre nocturne"
        case .artDeco: "Art déco"
        case .amber: "Verre ambré"
        case .ceramic: "Bleu céramique"
        }
    }
    public var subtitle: String {
        switch self {
        case .glass: "Plaque translucide, icônes teintées."
        case .vivid: "Pastilles pleines, couleurs franches."
        case .smoked: "Plaque sombre et sobre."
        case .neon: "Contour lumineux aux couleurs de l’écran."
        case .floating: "Icônes séparées, sans plaque."
        case .tactile: "Carrés arrondis en dégradé sur verre clair, comme un téléphone."
        case .pebbles: "Ronds aux tons doux, plaque en pilule, sélection en gélule."
        case .frost: "Verre dépoli, coins doux, trait sous l’écran ouvert."
        case .gel: "Gel brillant sur fines rayures, triangle sous l’écran ouvert. 2001."
        case .hills: "Bleu franc, boutons ronds et brillants. 2001."
        case .bevel: "Gris en relief, bouton enfoncé, pixels de 1995."
        case .eightColor: "Gris biseauté et bleu, pixels fins de 1992."
        case .fourColor: "Bleu, blanc, noir et orange, pixels de 1987."
        case .greenDesk: "Noir et blanc sur fond vert, sélection inversée. 1985."
        case .phosphor: "Vert sur noir, gros pixels, vidéo inverse. 1977."
        case .neon90: "Tuiles violettes, pictogrammes néon aux couleurs vives."
        case .nightGlass: "Verre bleu nuit, pictogrammes pastel et reflets."
        case .amber: "Verre ambré et pictogrammes ivoire."
        case .ceramic: "Émail bleu profond et liserés dorés."
        case .artDeco: "Cadres de cuivre aux angles ciselés, pictogrammes de métal."
        }
    }
}

/// What the theme dresses: "fait theme general pas que dock, ou au choix
/// donc theme general et on choisit que doc ou le reste" (David, 28/11).
/// A theme kept for the windows leaves the plain glass to the dock; kept
/// for the dock, it leaves the glass to the windows.
public enum FluxThemeScope: String, CaseIterable, Identifiable, Sendable {
    case everywhere, dock, windows
    public static let storageKey = "fluxiptv.theme.scope.v1"
    public static let defaultValue: Self = .everywhere
    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .everywhere: "Le dock et les fenêtres"
        case .dock: "Le dock seulement"
        case .windows: "Les fenêtres seulement"
        }
    }
    public var dressesDock: Bool { self != .windows }
    public var dressesWindows: Bool { self != .dock }
    /// The theme the bar is drawn in.
    public func dockTheme(_ chosen: FluxDockTheme) -> FluxDockTheme { dressesDock ? chosen : .glass }
    /// The theme the windows are drawn in; nil keeps their glass.
    public func windowTheme(_ chosen: FluxDockTheme) -> FluxDockTheme? {
        dressesWindows && chosen.dressesWindows ? chosen : nil
    }
}

extension FluxDockTheme {
    /// The glass of the app is already that of Verre, and a window cannot
    /// do without a plate as the icons of Sans fond do: both keep it.
    public var dressesWindows: Bool { self != .glass && self != .floating }
}

/// Destinations of the bar. Their order is a user preference; a destination
/// added by a later version joins the end of a saved order.
public enum FluxDockItem: String, CaseIterable, Identifiable, Sendable {
    case live, movie, series, search, favorites, settings
    public static let orderKey = "fluxiptv.dock.order.v1"
    public static let magnifyKey = "fluxiptv.dock.magnify.v1"
    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .live: "TV"
        case .movie: "Films"
        case .series: "Séries"
        case .search: "Recherche"
        case .favorites: "Favoris"
        case .settings: "Réglages"
        }
    }
    /// Identifier shared with the keyboard and remote focus model.
    public var focusID: String {
        switch self {
        case .live: "tab-live"
        case .movie: "tab-movie"
        case .series: "tab-series"
        case .search: "search"
        case .favorites: "tab-favorites"
        case .settings: "settings"
        }
    }
    public var mediaKind: IPTVMediaKind? {
        switch self {
        case .live: .live
        case .movie: .movie
        case .series: .series
        default: nil
        }
    }
    public init?(focusID: String) {
        guard let match = Self.allCases.first(where: { $0.focusID == focusID }) else { return nil }
        self = match
    }
    public init(kind: IPTVMediaKind) {
        switch kind {
        case .live: self = .live
        case .movie: self = .movie
        case .series: self = .series
        }
    }

    /// Unknown and repeated entries are dropped; missing destinations follow.
    public static func order(from stored: String) -> [FluxDockItem] {
        var result: [FluxDockItem] = []
        for token in stored.split(separator: ",") {
            guard let item = FluxDockItem(rawValue: token.trimmingCharacters(in: .whitespaces)),
                  !result.contains(item) else { continue }
            result.append(item)
        }
        #if os(tvOS)
        let defaults: [FluxDockItem] = [.live, .movie, .series, .search, .settings, .favorites]
        #else
        let defaults = allCases
        #endif
        for item in defaults where !result.contains(item) { result.append(item) }
        return result
    }
    public static func stored(_ order: [FluxDockItem]) -> String {
        order.map(\.rawValue).joined(separator: ",")
    }
    /// Places `item` at `index` of the complete order; an index outside the
    /// bar is clamped to its ends.
    public static func moving(_ item: FluxDockItem, to index: Int, in order: [FluxDockItem]) -> [FluxDockItem] {
        var result = order.filter { $0 != item }
        guard result.count == order.count - 1 else { return order }
        result.insert(item, at: max(0, min(result.count, index)))
        return result
    }
}

/// macOS-style magnification of equally sized cells along one axis. Positions
/// are measured from the start of the first cell, before any magnification.
/// A divider may stand before some cells, as between the parts of the Dock
/// of a Mac: it takes a fixed room that never grows.
public struct FluxDockMagnifier: Equatable, Sendable {
    public struct Layout: Equatable, Sendable {
        /// Scale of each cell.
        public let scales: [Double]
        /// Displacement of each cell centre along the axis.
        public let offsets: [Double]
        /// Displacement of the bar's first edge (zero or negative).
        public let leading: Double
        /// Displacement of the bar's last edge (zero or positive).
        public let trailing: Double
    }

    public var count: Int
    public var cell: Double
    public var spacing: Double
    public var maximumScale: Double
    public var radius: Double
    /// Cells that a divider precedes, in increasing order, and its room.
    public var breaks: [Int]
    public var gap: Double

    public init(count: Int, cell: Double, spacing: Double, maximumScale: Double, radius: Double,
                breaks: [Int] = [], gap: Double = 0) {
        self.count = max(0, count)
        self.cell = max(1, cell)
        self.spacing = max(0, spacing)
        self.maximumScale = max(1, maximumScale)
        self.radius = max(1, radius)
        // A divider stands between two cells: never before the first.
        let limit = self.count
        self.breaks = Array(Set(breaks.filter { $0 > 0 && $0 < limit })).sorted()
        self.gap = max(0, gap)
    }

    public var pitch: Double { cell + spacing }
    public var length: Double {
        count == 0 ? 0 : Double(count) * cell + Double(count - 1) * spacing + Double(breaks.count) * gap
    }
    /// Where a cell starts, the dividers before it included.
    public func start(_ index: Int) -> Double {
        Double(index) * pitch + Double(breaks.prefix { $0 <= index }.count) * gap
    }
    public func center(_ index: Int) -> Double { start(index) + cell / 2 }
    /// Middle of the divider that stands before a cell.
    public func divider(before index: Int) -> Double { start(index) - (spacing + gap) / 2 }

    /// Index of the cell at an unmagnified position; a position between
    /// two cells belongs to the one before it.
    public func index(at position: Double) -> Int? {
        guard count > 0, position.isFinite else { return nil }
        var index = Int(max(0, min(Double(count - 1), (position / pitch).rounded(.down))))
        while index > 0, start(index) > position { index -= 1 }
        return index
    }

    /// The point under the pointer keeps its place: cells before it move
    /// toward the start, cells after it toward the end, as the system Dock does.
    public func layout(pointer: Double?, intensity: Double = 1) -> Layout {
        let rest = Layout(scales: Array(repeating: 1, count: count), offsets: Array(repeating: 0, count: count),
                          leading: 0, trailing: 0)
        guard count > 0, let pointer, pointer.isFinite, intensity.isFinite, intensity > 0 else { return rest }
        let strength = min(1, intensity) * (maximumScale - 1)
        var scales: [Double] = []
        scales.reserveCapacity(count)
        for index in 0..<count {
            let distance = abs(center(index) - pointer) / radius
            // Raised cosine: full size under the pointer, at rest at the radius,
            // with no visible step at either end.
            let falloff = distance >= 1 ? 0 : (cos(distance * .pi) + 1) / 2
            scales.append(1 + strength * falloff)
        }
        let growth = scales.map { cell * ($0 - 1) }
        var before: [Double] = []
        before.reserveCapacity(count)
        var total = 0.0
        for value in growth { before.append(total); total += value }
        // Growth accumulated up to the pointer itself, linear inside a cell.
        let anchor: Double
        if pointer <= 0 { anchor = 0 }
        else if pointer >= length { anchor = total }
        else {
            let index = index(at: pointer) ?? 0
            let inside = min(1, max(0, (pointer - start(index)) / cell))
            anchor = before[index] + growth[index] * inside
        }
        let offsets = (0..<count).map { before[$0] + growth[$0] / 2 - anchor }
        return Layout(scales: scales, offsets: offsets, leading: -anchor, trailing: total - anchor)
    }
}

public enum FluxDockNavigation {
    /// Routes one direction between the bar and the screen it serves.
    /// `content` performs the screen's own move and returns the identifier it
    /// received when the selection already sits on that edge.
    ///
    /// A fresh press — not a key held down — leaves no key without effect
    /// (`beyond`): `backID` is the Back key of the bar, `topID` the control
    /// at the top of the screen.
    public static func move(from current: String?, action: RemoteAction, position: FluxDockPosition,
                            dockIDs: [String], preferredDockID: String?, entryID: String?,
                            backID: String? = nil, topID: String? = nil, fresh: Bool = false,
                            content: (String?, RemoteAction) -> String?) -> String? {
        guard !dockIDs.isEmpty else { return content(current, action) }
        if let current, let index = dockIDs.firstIndex(of: current) {
            if fresh, let around = beyond(current, action: action, position: position, dockIDs: dockIDs,
                                          preferredDockID: preferredDockID, backID: backID, topID: topID) { return around }
            let previous: RemoteAction = position.isVertical ? .up : .left
            let next: RemoteAction = position.isVertical ? .down : .right
            if action == previous { return dockIDs[max(0, index - 1)] }
            if action == next { return dockIDs[min(dockIDs.count - 1, index + 1)] }
            if action == position.inward { return entryID ?? content(nil, action) ?? current }
            return current
        }
        let target = content(current, action)
        guard target == nil || target == current else { return target }
        if action == position.outward { return preferred(preferredDockID, in: dockIDs) }
        guard fresh else { return target }
        return beyond(current, action: action, position: position, dockIDs: dockIDs,
                      preferredDockID: preferredDockID, backID: backID, topID: topID) ?? target
    }

    /// Where a press leads from a control that has nothing beyond it in
    /// that direction, so that a remote finds no dead key. From the screen:
    /// Left goes to the Back key of the bar, and every other way to the
    /// icon of the screen; on Apple TV, the screen first sends Right round
    /// to its left (`DeskWrap`). Along the bar, past one end comes the other
    /// end; away from the screen comes the top of the screen. Nil when the
    /// press has somewhere to go already.
    public static func beyond(_ current: String?, action: RemoteAction, position: FluxDockPosition,
                              dockIDs: [String], preferredDockID: String?, backID: String?, topID: String?) -> String? {
        guard !dockIDs.isEmpty, [.up, .down, .left, .right].contains(action) else { return nil }
        if let current, let index = dockIDs.firstIndex(of: current) {
            let previous: RemoteAction = position.isVertical ? .up : .left
            let next: RemoteAction = position.isVertical ? .down : .right
            if action == previous { return index == 0 && dockIDs.count > 1 ? dockIDs.last : nil }
            if action == next { return index == dockIDs.count - 1 && dockIDs.count > 1 ? dockIDs.first : nil }
            if action == position.outward { return topID }
            return nil
        }
        if action == .left, action != position.outward, let backID, dockIDs.contains(backID) { return backID }
        return preferred(preferredDockID, in: dockIDs)
    }

    private static func preferred(_ id: String?, in dockIDs: [String]) -> String? {
        id.flatMap { dockIDs.contains($0) ? $0 : nil } ?? dockIDs.first
    }
}

/// Where Right past the right edge of a screen comes round to: the control
/// furthest left at the height of the one it leaves, as a line of text goes
/// on at the start of the line. "quand on va au bout à droite dans une
/// fenêtre, au lieu d'aller dans la barre dock, on reste normal comme le
/// reste, on repart à gauche à même hauteur" (David, 27/11).
public enum DeskWrap {
    /// How far above or below the middle of the control left a control may
    /// stand and still be at its height, in points.
    public static let tolerance = 24.0

    /// `from`: the frame of the control left; `candidates`: the controls of
    /// the screen, the bar left out. Among those to its left, the one
    /// furthest left that crosses its height, the nearest in height first;
    /// without one, the nearest in height, the furthest left first.
    public static func leftmost(atHeightOf from: CGRect, among candidates: [(id: String, frame: CGRect)]) -> String? {
        guard !from.isNull, !from.isEmpty else { return nil }
        let line = Double(from.midY)
        func distance(_ frame: CGRect) -> Double {
            max(0, Double(frame.minY) - line, line - Double(frame.maxY))
        }
        let shown = candidates.filter { !$0.frame.isNull && !$0.frame.isEmpty && $0.frame.midX < from.midX }
        let level = shown.filter { distance($0.frame) <= tolerance }
        if let best = level.min(by: { a, b in
            abs(a.frame.minX - b.frame.minX) > 0.5 ? a.frame.minX < b.frame.minX : distance(a.frame) < distance(b.frame)
        }) { return best.id }
        return shown.min(by: { a, b in
            let da = distance(a.frame), db = distance(b.frame)
            return abs(da - db) > 0.5 ? da < db : a.frame.minX < b.frame.minX
        })?.id
    }
}

/// Tells a fresh press of an arrow from a key held down and from a press
/// that closely follows another: only a fresh press crosses an edge of the
/// screen or goes round the bar, so that a run of presses stops at the
/// edge, and the next one, after a pause, goes beyond it.
public final class FluxPressCadence {
    /// Seconds without an arrow after which a press is a fresh one.
    public static let pause: Double = 0.4
    private var last = -Double.infinity

    public init() {}

    /// Records a press of an arrow at `time`, in seconds, and tells whether it is fresh.
    public func press(at time: Double, held: Bool = false) -> Bool {
        defer { last = time }
        return !held && time - last >= Self.pause
    }
}

extension Sequence {
    /// The first `maxLength` elements in the order `areInIncreasingOrder`
    /// gives: those of `sorted(by:).prefix(maxLength)`, equal ones in the
    /// order of the sequence. It is read once, and only what is kept is
    /// ordered. The dock shows the first titles of a list by name at each
    /// move along it: a list of 200 titles sorted whole took 1.3 ms on a
    /// Mac, read once 0.1 ms; of 2,000, 9 ms and 0.4 ms. An Apple TV HD is
    /// about ten times slower.
    public func sortedPrefix(_ maxLength: Int,
                             by areInIncreasingOrder: (Element, Element) throws -> Bool) rethrows -> [Element] {
        guard maxLength > 0 else { return [] }
        var kept: [Element] = []
        kept.reserveCapacity(maxLength + 1)
        for element in self {
            // Not before the last one kept: a sort would leave it after.
            if kept.count == maxLength, try !areInIncreasingOrder(element, kept[maxLength - 1]) { continue }
            // After the ones it does not come before, as a stable sort leaves it.
            var low = 0, high = kept.count
            while low < high {
                let middle = (low + high) / 2
                if try areInIncreasingOrder(element, kept[middle]) { high = middle } else { low = middle + 1 }
            }
            kept.insert(element, at: low)
            if kept.count > maxLength { kept.removeLast() }
        }
        return kept
    }
}
