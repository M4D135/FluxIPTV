import SwiftUI

/// How the films and the series stand in their catalogue. The same choices
/// stand in the settings and beside the titles themselves, where each one
/// shows what it does at once.
struct CatalogLookChoices: View {
    static let first = "Présentation des films et des séries"
    @FluxSetting(CatalogLook.storageKey) private var look = CatalogLook.defaultValue
    @FluxSetting(CatalogSpacing.storageKey) private var spacing = CatalogSpacing.defaultValue
    #if !os(iOS)
    @FluxSetting(FluxAppearance.densityKey) private var density = "cinema"
    #endif

    var body: some View {
        DeskChoice(title: Self.first, options: CatalogLook.allCases.map { ($0, $0.title) }, selection: $look)
        #if !os(iOS)
        DeskChoice(title: "Taille des cartes", options: [("cinema", "Grand écran"), ("compact", "Compacte")], selection: $density)
        #endif
        DeskChoice(title: "Espace entre les titres", options: CatalogSpacing.allCases.map { ($0, $0.title) }, selection: $spacing)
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
        content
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
