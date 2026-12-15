import SwiftUI

/// How the films and the series stand in their catalogue. The same choices
/// stand in the settings and beside the titles themselves, where each one
/// shows what it does at once.
struct CatalogLookChoices: View {
    static let first = "Présentation des films et des séries"
    @FluxSetting(CatalogLook.storageKey) private var look = CatalogLook.defaultValue
    @FluxSetting(CatalogSpacing.storageKey) private var spacing = CatalogSpacing.defaultValue
    @FluxSetting(CatalogSleeveNames.storageKey) private var names = CatalogSleeveNames.defaultValue
    #if !os(iOS)
    @FluxSetting(FluxAppearance.densityKey) private var density = "cinema"
    #endif

    var body: some View {
        DeskChoice(title: Self.first, options: CatalogLook.allCases.map { ($0, $0.title) }, selection: $look)
        // The cards and the list carry their names on them.
        if look.isSleeve {
            DeskChoice(title: "Noms sous les jaquettes", options: CatalogSleeveNames.allCases.map { ($0, $0.title) }, selection: $names)
        }
        #if !os(iOS)
        DeskChoice(title: "Taille des cartes", options: [("cinema", "Grand écran"), ("compact", "Compacte")], selection: $density)
        #endif
        DeskChoice(title: "Espace entre les titres", options: CatalogSpacing.allCases.map { ($0, $0.title) }, selection: $spacing)
    }
}

/// How the column gathers the titles of the films and of the series, and in
/// which order it names the categories of the provider (David, 15/12/2026).
/// The channels keep their categories, in the order chosen.
struct CatalogGroupingChoices: View {
    /// Whether the titles have a year, a genre and a rating to be gathered
    /// by: the films and the series, not the channels.
    var gathers = true
    /// Whether the order of the categories is offered whatever the way of
    /// gathering the films: the settings, where it also orders the channels.
    var ordersAlways = false
    @FluxSetting(CatalogGrouping.storageKey) private var grouping = CatalogGrouping.defaultValue
    @FluxSetting(CatalogGroupOrder.storageKey) private var groupOrder = CatalogGroupOrder.defaultValue

    var body: some View {
        if gathers {
            DeskChoice(title: "Regroupement", options: CatalogGrouping.allCases.map { ($0, $0.title) }, selection: $grouping)
        }
        if ordersAlways || !gathers || grouping == .provider {
            DeskChoice(title: "Ordre des catégories", options: CatalogGroupOrder.allCases.map { ($0, $0.title) }, selection: $groupOrder)
        }
    }
}

/// The name of a month a group of the column stands for, « Décembre 2026 »,
/// in the language of the interface: written once per language.
enum CatalogMonthTitles {
    private static let lock = NSLock()
    nonisolated(unsafe) private static var titles: [String: String] = [:]

    static func title(_ key: String) -> String {
        let language = InterfaceLanguage.current, kept = language + "|" + key
        lock.lock()
        if let title = titles[kept] { lock.unlock(); return title }
        lock.unlock()
        let parts = key.split(separator: "-")
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "UTC") ?? calendar.timeZone
        guard parts.count == 2, let year = Int(parts[0]), let month = Int(parts[1]),
              let date = calendar.date(from: DateComponents(year: year, month: month, day: 15)) else { return key }
        let formatter = DateFormatter()
        formatter.calendar = calendar
        formatter.timeZone = calendar.timeZone
        formatter.locale = Locale(identifier: language)
        formatter.setLocalizedDateFormatFromTemplate("LLLLyyyy")
        let written = formatter.string(from: date)
        let title = written.prefix(1).uppercased() + written.dropFirst()
        lock.lock()
        if titles.count > 400 { titles.removeAll() }
        titles[kept] = title
        lock.unlock()
        return title
    }
}

/// These choices beside the catalogue, which changes behind them as they are
/// made: a long press on a title asks for them.
struct CatalogDisplayPanel: View {
    /// The way the catalogue runs now, chosen or not.
    @Binding var axis: CatalogScrollAxis
    /// Whether the list behind it follows the order of the titles: some have
    /// one of their own.
    let ordered: Bool
    /// Whether the catalogue behind it holds films or series, which the
    /// column can gather by a fact of each.
    var gathers = true
    let close: () -> Void
    @FluxSetting(CatalogLook.storageKey) private var look = CatalogLook.defaultValue
    @FluxSetting(CatalogOrder.storageKey) private var order = CatalogOrder.provider
    #if os(tvOS)
    @FocusState private var focus: String?
    #elseif os(macOS)
    @State private var keys = DeskKeys()
    @FocusState private var hasKeys: Bool
    #endif

    /// The choice in use of the first question, where the remote starts.
    private var entry: String {
        "choice-\(CatalogLookChoices.first)-\(CatalogLook.allCases.firstIndex(of: look) ?? 0)"
    }

    var body: some View {
        let content = VStack(alignment: .leading, spacing: Desk.pt(17)) {
            VStack(alignment: .leading, spacing: Desk.pt(4)) {
                Text("Affichage").font(Desk.font(.title2, .bold))
                Text("Chaque choix se voit tout de suite dans le catalogue.")
                    .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            CatalogLookChoices()
            DeskChoice(title: "Défilement du catalogue", options: CatalogScrollAxis.allCases.map { ($0, $0.title) }, selection: $axis)
            CatalogGroupingChoices(gathers: gathers)
            if ordered { DeskChoice(title: "Ordre des titres", options: CatalogOrder.allCases.map { ($0, $0.title) }, selection: $order) }
            Button(action: close) { Text("Terminé") }
                .deskKey(prominent: true)
                .deskTarget("display-done", perform: close)
                .accessibilityIdentifier("catalog-display-done")
        }
        .foregroundStyle(.white)
        .padding(Desk.pt(22))
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("catalog-display")
        #if os(iOS)
        ScrollView { content.frame(maxWidth: .infinity, alignment: .leading) }.fluxWindow(radius: Desk.pt(26))
        #else
        // Taller than the screen with all its choices, it runs under the
        // remote, and under the arrows of a Mac; it keeps its own height
        // where they all stand.
        ViewThatFits(in: .vertical) {
            content
            ScrollViewReader { proxy in
                ScrollView(.vertical, showsIndicators: false) { content.frame(maxWidth: .infinity, alignment: .leading) }
                    #if os(macOS)
                    .onAppear { keys.scroll = { id in withAnimation(.easeOut(duration: 0.18)) { proxy.scrollTo(id) } } }
                    .onDisappear { keys.scroll = nil }
                    #endif
            }
        }
            .frame(width: Desk.pt(430), alignment: .leading)
            .fluxWindow(radius: Desk.pt(26))
            #if os(tvOS)
            .environment(\.deskPointerFocus, $focus)
            .focusSection()
            .onAppear { Task { @MainActor in await Task.yield(); focus = entry } }
            #else
            .environment(keys)
            .coordinateSpace(name: DeskKeys.space)
            .onPreferenceChange(DeskTargetFrames.self) { [keys] in keys.update($0) }
            .focusable().focused($hasKeys).focusEffectDisabled()
            .onKeyPress(keys: [.upArrow, .downArrow, .leftArrow, .rightArrow, .return, .space, .escape]) { press in key(press) }
            .onAppear { Task { @MainActor in await Task.yield(); hasKeys = true } }
            #endif
        #endif
    }

    #if os(macOS)
    /// The arrows go from choice to choice as the remote of a television
    /// does; the first one puts the ring on the choice in use.
    private func key(_ press: KeyPress) -> KeyPress.Result {
        let action: RemoteAction
        switch press.key {
        case .escape: close(); return .handled
        case .upArrow: action = .up
        case .downArrow: action = .down
        case .leftArrow: action = .left
        case .rightArrow: action = .right
        default: return keys.activate() ? .handled : .ignored
        }
        if keys.focus == nil { keys.place(entry, acting: false) }
        else if let next = keys.neighbour(action) { keys.place(next) }
        return .handled
    }
    #endif
}
