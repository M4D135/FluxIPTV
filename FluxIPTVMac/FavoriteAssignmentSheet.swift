import SwiftUI

/// Changes in this panel are written to the library as each membership is toggled.
struct FavoriteAssignmentSheet: View {
    let item: IPTVItem
    let close: () -> Void
    /// What of this title the dock can keep: the title itself and, from the
    /// screen of a series, its season or one of its episodes. Empty where
    /// there is no dock.
    var dockChoices: [DockShortcut] = []
    /// The choice shown first: the one whose icon was asked about.
    var dockPreferred: String? = nil
    @EnvironmentObject private var library: IPTVLibrary
    /// The preset last written (lot F3, mission 0.9.64): the glass of this
    /// panel is taken in Quality only, as the mission asks.
    @AppStorage(FluxGraphics.appliedKey) private var appliedPreset = ""
    @State private var creating = false
    @State private var newName = ""
    @State private var validationError: String?
    @FocusState private var nameFocused: Bool
    #if !os(iOS)
    /// Control under the remote or the keys: each one draws its own highlight.
    @FocusState private var focus: String?
    @FocusState private var sectionFocused: Bool
    @State private var dockChoice = 0
    @State private var creatingSection = false
    @State private var newSection = ""
    /// What is being created is a folder of the dock, not a section; and
    /// the folder it is made in, nil for the bar itself.
    @State private var creatingFolder = false
    @State private var folderParent: String?
    #endif
    #if os(macOS)
    @State private var hovered: String?
    /// The ring of the keys shows once a key has been used.
    @State private var keyboard = false
    #endif

    private var lists: [FavoritePreset] { library.presets.lists(for: item.kind) }

    var body: some View {
        #if os(iOS)
        standard.onChange(of: item.id) { _, _ in initialize() }
        #else
        desk.onChange(of: item.id) { _, _ in initialize() }
        #endif
    }

    private func toggle(_ preset: FavoritePreset) {
        library.toggleFavorite(item, in: preset.id)
        validationError = nil
    }

    private func createList() {
        guard library.assignFavorites(item, to: library.favoriteMembership(of: item).listIDs, creating: newName) else {
            validationError = "Choisissez un nom unique de 1 à 60 caractères."
            return
        }
        creating = false
        newName = ""
        validationError = nil
        #if !os(iOS)
        focus = "create"
        #endif
    }

    private func initialize() {
        creating = false
        newName = ""
        validationError = nil
        #if !os(iOS)
        dockChoice = dockChoices.firstIndex { $0.id == dockPreferred } ?? 0
        creatingSection = false
        newSection = ""
        creatingFolder = false
        folderParent = nil
        #endif
    }

    #if !os(iOS)
    // MARK: Desk: the same panel on a television and on a Mac

    /// The sections of the bar, then its folders, each followed by those
    /// it holds.
    private var sections: [DockSection] { library.dockShelf.tree.map(\.section) }
    private var choice: DockShortcut? { dockChoices.indices.contains(dockChoice) ? dockChoices[dockChoice] : nil }
    private var savedSectionNames: String {
        guard let choice else { return "" }
        let kept = library.dockShelf.sections(holding: choice.id)
        return sections.filter { kept.contains($0.id) }.map(sectionTitle).joined(separator: ", ")
    }

    private func toggleSection(_ section: DockSection, for shortcut: DockShortcut) {
        var ids = library.dockShelf.sections(holding: shortcut.id)
        if !ids.insert(section.id).inserted { ids.remove(section.id) }
        _ = library.assignDock(shortcut, to: ids)
        validationError = nil
    }

    private func createSection() {
        guard let choice else { return }
        guard library.assignDock(choice, to: library.dockShelf.sections(holding: choice.id), creating: newSection,
                                 folded: creatingFolder, in: creatingFolder ? folderParent : nil) else {
            validationError = "Choisissez un nom de 1 à 40 caractères, sans « / », unique à cet emplacement."
            return
        }
        creatingSection = false
        newSection = ""
        validationError = nil
        focus = creatingFolder ? "dock-create-folder" : "dock-create"
    }

    private var canForgetRecent: Bool {
        guard let choice else { return false }
        return library.dockShelf.recents.contains { $0.id == choice.id }
    }

    private func forgetRecent() {
        if let choice { library.forgetDockRecent(choice.id) }
        focus = "dock-0"
    }

    /// A folder is named with those above it: « Films › Action ». The first
    /// section bears the name the app gave it, in French, until it is renamed.
    private func sectionTitle(_ section: DockSection) -> String {
        if section.isFolder { return library.dockShelf.path(to: section.id).map(\.name).joined(separator: " › ") }
        return section.isDefault ? InterfaceLanguage.text(section.name) : section.name
    }
    private func sectionMark(_ section: DockSection) -> String? {
        section.isDefault ? "dock.rectangle" : section.isFolder ? (section.symbol ?? "folder.fill") : nil
    }
    /// Where a new folder may be made: the bar, or a folder that is not too deep.
    private var folderParents: [String?] {
        [nil] + library.dockShelf.tree.filter { $0.section.isFolder && $0.depth + 1 < DockShelf.folderDepth }.map { Optional($0.section.id) }
    }
    private var folderParentTitle: String {
        folderParent.flatMap { library.dockShelf.section(id: $0) }.map(sectionTitle) ?? InterfaceLanguage.text("Le dock")
    }
    private func cycleFolderParent() {
        let options = folderParents
        let index = options.firstIndex(of: folderParent) ?? 0
        folderParent = options[(index + 1) % options.count]
        validationError = nil
    }
    private func toggleCreation(folder: Bool) {
        if creatingSection && creatingFolder == folder { creatingSection = false }
        else { creatingSection = true; creatingFolder = folder }
        validationError = nil
        #if os(macOS)
        sectionFocused = creatingSection
        #endif
    }

    /// The controls, row by row, for the arrows of a keyboard. A remote
    /// finds them by where they stand.
    private var grid: [[String]] {
        var rows = lists.indices.map { ["list-\($0)"] }
        rows.append(["create"])
        if creating { rows.append(["create-list-confirm"]) }
        if !dockChoices.isEmpty {
            if dockChoices.count > 1 { rows.append(dockChoices.indices.map { "dock-choice-\($0)" }) }
            rows += sections.indices.map { ["dock-\($0)"] }
            if canForgetRecent { rows.append(["dock-forget-recent"]) }
            rows += [["dock-create"], ["dock-create-folder"]]
            if creatingSection && creatingFolder && folderParents.count > 1 { rows.append(["dock-parent"]) }
        }
        if creatingSection { rows.append(["dock-create-confirm"]) }
        return rows
    }

    private var desk: some View {
        let panel = VStack(alignment: .leading, spacing: Desk.pt(12)) {
            VStack(alignment: .leading, spacing: Desk.pt(4)) {
                Text(dockChoices.isEmpty ? "Favoris et listes" : "Favoris, listes et dock").font(Desk.font(.title2, .bold))
                Text(item.name).font(Desk.font(.headline)).foregroundStyle(.white.opacity(0.85)).lineLimit(2)
                if !savedSectionNames.isEmpty {
                    Label("En favori dans le dock · \(savedSectionNames)", systemImage: "star.fill")
                        .font(Desk.font(.callout, .semibold)).foregroundStyle(.yellow)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            ScrollViewReader { reader in
                ScrollView {
                    VStack(alignment: .leading, spacing: Desk.pt(7)) {
                        if !dockChoices.isEmpty { heading("LISTES") }
                        ForEach(Array(lists.enumerated()), id: \.element.id) { index, preset in
                            let chosen = preset.itemIDs.contains(item.id)
                            row("list-\(index)", symbol: chosen ? "checkmark.circle.fill" : "circle",
                                tint: chosen ? .cyan : .secondary, title: preset.name,
                                mark: preset.isDefault ? (chosen ? "star.fill" : "star") : nil) { toggle(preset) }
                                .accessibilityValue(chosen ? "Sélectionnée" : "Non sélectionnée")
                        }
                        row("create", symbol: creating ? "minus.circle" : "plus.circle", tint: .secondary,
                            title: creating ? "Annuler la nouvelle liste" : "Créer une nouvelle liste", mark: nil) {
                            creating.toggle(); validationError = nil
                            #if os(macOS)
                            nameFocused = creating
                            #endif
                        }
                        if creating {
                            field("Nom de la nouvelle liste", text: $newName, focused: $nameFocused, identifier: "favorite-name", submit: createList)
                            row("create-list-confirm", symbol: "plus", tint: .cyan, title: "Créer", mark: nil, action: createList)
                            Text("Le contenu sera également ajouté à cette nouvelle liste.")
                                .font(Desk.font(.caption)).foregroundStyle(.secondary)
                        }
                        if !dockChoices.isEmpty { dockRows }
                    }
                    // Room for the highlight of the first and the last row.
                    .padding(.horizontal, Desk.pt(6)).padding(.vertical, Desk.pt(6))
                }
                #if os(tvOS)
                .focusSection()
                #else
                .onChange(of: focus) { _, id in
                    if let id, keyboard { reader.scrollTo(id, anchor: .center) }
                }
                #endif
            }
            if let validationError {
                Text(LocalizedStringKey(validationError)).font(Desk.font(.callout)).foregroundStyle(.orange)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(Desk.pt(22))
        .frame(width: Desk.pt(dockChoices.isEmpty ? 520 : 560))
        .frame(maxHeight: Desk.pt(dockChoices.isEmpty ? 500 : 640))
        .fixedSize(horizontal: false, vertical: true)
        .foregroundStyle(.white)
        #if os(macOS)
        .onKeyPress(keys: [.upArrow, .downArrow, .leftArrow, .rightArrow, .return, .space, .escape]) { press in key(press) }
        #endif
        .onAppear {
            initialize()
            // The remote starts on the first list, where the choice is made.
            Task { @MainActor in await Task.yield(); focus = lists.isEmpty ? "create" : "list-0" }
        }
        // The glass of the panels, in Quality only (lot F3, mission 0.9.64):
        // the panel of the options of a title was flat while its peers wear
        // the glass; elsewhere it stays exactly as it was.
        return appliedPreset == FluxQualityPreset.quality.rawValue ? AnyView(panel.fluxWindow(radius: Desk.pt(26))) : AnyView(panel)
    }

    /// The sections of the dock that keep this title, as the lists above
    /// keep it: chosen here, created and named here.
    @ViewBuilder private var dockRows: some View {
        heading("DOCK").padding(.top, Desk.pt(10))
        if dockChoices.count > 1 {
            // A series, one of its seasons or one of its episodes.
            HStack(spacing: Desk.pt(8)) {
                ForEach(Array(dockChoices.enumerated()), id: \.element.id) { index, option in
                    chip("dock-choice-\(index)", title: chipTitle(option), chosen: index == dockChoice,
                         kept: !library.dockShelf.sections(holding: option.id).isEmpty) {
                        dockChoice = index; validationError = nil
                    }
                }
            }
        }
        if let choice {
            ForEach(Array(sections.enumerated()), id: \.element.id) { index, section in
                let chosen = library.dockShelf.sections(holding: choice.id).contains(section.id)
                row("dock-\(index)", symbol: chosen ? "checkmark.circle.fill" : "circle",
                    tint: chosen ? .cyan : .secondary, title: sectionTitle(section),
                    mark: sectionMark(section)) {
                    toggleSection(section, for: choice)
                }
                .accessibilityValue(chosen ? "Sélectionnée" : "Non sélectionnée")
            }
            if canForgetRecent {
                row("dock-forget-recent", symbol: "minus.circle", tint: .orange,
                    title: "Retirer des récents du dock", mark: nil, action: forgetRecent)
            }
            let section = creatingSection && !creatingFolder, folder = creatingSection && creatingFolder
            row("dock-create", symbol: section ? "minus.circle" : "plus.circle", tint: .secondary,
                title: section ? "Annuler la nouvelle section" : "Créer une section du dock", mark: nil) {
                toggleCreation(folder: false)
            }
            row("dock-create-folder", symbol: folder ? "minus.circle" : "folder.badge.plus", tint: .secondary,
                title: folder ? "Annuler le nouveau dossier" : "Créer un dossier du dock", mark: nil) {
                toggleCreation(folder: true)
            }
            if folder && folderParents.count > 1 {
                // In the bar, or in a folder: OK goes from one to the next.
                row("dock-parent", symbol: "arrow.turn.down.right", tint: .secondary,
                    title: InterfaceLanguage.format("Dans : %@", folderParentTitle), mark: folderParent == nil ? "dock.rectangle" : "folder.fill") {
                    cycleFolderParent()
                }
            }
            if creatingSection {
                field(creatingFolder ? "Nom du dossier" : "Nom de la section", text: $newSection, focused: $sectionFocused,
                      identifier: "favorite-section-name", submit: createSection)
                row("dock-create-confirm", symbol: "plus", tint: .cyan, title: "Créer", mark: nil, action: createSection)
            }
            Text(folder ? "« \(choice.title) » ira dans ce dossier : une icône du dock, qui s’ouvre en éventail."
                 : section ? "« \(choice.title) » ira dans cette section, à part dans le dock."
                 : "Une section se tient à part dans le dock, entre deux séparateurs ; un dossier y est une seule icône, qui s’ouvre en éventail.")
                .font(Desk.font(.caption)).foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private func chipTitle(_ option: DockShortcut) -> LocalizedStringKey {
        switch option.target {
        case .channel: "La chaîne"
        case .film: "Le film"
        case .series: "La série"
        case .season: option.season.map { "Saison \($0)" } ?? "La saison"
        case .episode: option.badge.map { LocalizedStringKey($0.replacingOccurrences(of: "·", with: " ")) } ?? "L’épisode"
        }
    }

    private func heading(_ title: String) -> some View {
        Text(LocalizedStringKey(title)).font(Desk.font(.caption2, .semibold)).tracking(1.5).foregroundStyle(.secondary)
            .padding(.horizontal, Desk.pt(4))
    }

    private func lit(_ id: String) -> Bool {
        #if os(macOS)
        (keyboard && focus == id) || hovered == id
        #else
        focus == id
        #endif
    }

    private func field(_ prompt: String, text: Binding<String>, focused: FocusState<Bool>.Binding, identifier: String, submit: @escaping () -> Void) -> some View {
        HStack(spacing: Desk.pt(10)) {
            Image(systemName: "pencil").font(Desk.font(.callout)).foregroundStyle(.secondary)
            #if os(tvOS)
            // Under the remote the system draws the field light: its prompt
            // then needs a dark ink to stay readable.
            TextField(LocalizedStringKey(prompt), text: text,
                      prompt: Text(LocalizedStringKey(prompt)).foregroundStyle(focused.wrappedValue ? Color.black.opacity(0.55) : Color.white.opacity(0.55)))
                .textFieldStyle(.plain).font(Desk.font(.body)).focused(focused)
                .fluxPointerTarget(identifier, focused)
                .onSubmit(submit)
            #else
            TextField(LocalizedStringKey(prompt), text: text, prompt: Text(LocalizedStringKey(prompt)).foregroundStyle(Color.white.opacity(0.55)))
                .textFieldStyle(.plain).font(Desk.font(.body)).focused(focused)
                .onSubmit(submit)
                .padding(.vertical, Desk.pt(8))
            #endif
        }
        .padding(.leading, Desk.pt(14)).padding(.trailing, Desk.pt(4)).padding(.vertical, Desk.pt(4))
        .background(.black.opacity(0.22), in: RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous))
        .accessibilityIdentifier(identifier)
    }

    private func row(_ id: String, symbol: String, tint: Color, title: String, mark: String?,
                     action: @escaping () -> Void) -> some View {
        let focused = lit(id)
        let shape = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
        return Button(action: action) {
            HStack(spacing: Desk.pt(12)) {
                Image(systemName: symbol).font(Desk.font(.title3)).foregroundStyle(tint)
                Text(LocalizedStringKey(title)).font(Desk.font(.body, .medium)).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                if let mark { Image(systemName: mark).font(Desk.font(.callout)).foregroundStyle(.yellow) }
            }
            .padding(.horizontal, Desk.pt(14)).padding(.vertical, Desk.pt(11))
            .background(.white.opacity(focused ? 0.18 : 0.07), in: shape)
            .overlay(shape.strokeBorder(FluxSelection.frame(focused, otherwise: Color.white.opacity(0.12)), lineWidth: focused ? FluxSelection.line : 1).allowsHitTesting(false))
            .contentShape(shape)
        }
        .buttonStyle(FluxBareButtonStyle())
        .modifier(PanelFocus(focus: $focus, id: id))
        #if os(macOS)
        .onHover { inside in hovered = inside ? id : (hovered == id ? nil : hovered) }
        #endif
        .id(id)
        .accessibilityIdentifier("favorite-\(id)")
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "favorite-\(id)").allowsHitTesting(false))
        #endif
    }

    /// One of the things the dock can keep of a series. A dot marks the
    /// ones that a section already keeps.
    private func chip(_ id: String, title: LocalizedStringKey, chosen: Bool, kept: Bool, action: @escaping () -> Void) -> some View {
        let focused = lit(id)
        let shape = Capsule()
        return Button(action: action) {
            HStack(spacing: Desk.pt(6)) {
                if kept {
                    Circle().fill(chosen ? Color(red: 0, green: 0.48, blue: 0.62) : Color.cyan)
                        .frame(width: Desk.pt(8), height: Desk.pt(8))
                }
                Text(title).font(Desk.font(.callout, chosen ? .bold : .medium)).lineLimit(1).fixedSize()
            }
            .padding(.horizontal, Desk.pt(16)).padding(.vertical, Desk.pt(9))
            .foregroundStyle(chosen ? .black : .white)
            .background(chosen ? AnyShapeStyle(Color.white.opacity(0.92)) : AnyShapeStyle(Color.white.opacity(focused ? 0.18 : 0.07)), in: shape)
            .overlay(shape.strokeBorder(FluxSelection.frame(focused, otherwise: Color.white.opacity(0.14)), lineWidth: focused ? FluxSelection.line : 1).padding(focused ? -FluxSelection.line : 0).allowsHitTesting(false))
            .contentShape(shape)
        }
        .buttonStyle(FluxBareButtonStyle())
        .modifier(PanelFocus(focus: $focus, id: id))
        #if os(macOS)
        .onHover { inside in hovered = inside ? id : (hovered == id ? nil : hovered) }
        #endif
        .id(id)
        .accessibilityIdentifier("favorite-\(id)")
        .accessibilityValue(chosen ? "Sélectionné" : "")
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "favorite-\(id)").allowsHitTesting(false))
        #endif
    }

    #if os(macOS)
    /// The arrows walk the panel as the remote of a television does; Return
    /// and Space press what they are on. A field being typed keeps its keys.
    private func key(_ press: KeyPress) -> KeyPress.Result {
        if press.key == .escape { close(); return .handled }
        if nameFocused || sectionFocused { return .ignored }
        let rows = grid
        guard let current = focus, let r = rows.firstIndex(where: { $0.contains(current) }),
              let c = rows[r].firstIndex(of: current) else {
            keyboard = true; focus = rows.first?.first
            return .handled
        }
        switch press.key {
        case .upArrow, .downArrow:
            let target = max(0, min(rows.count - 1, r + (press.key == .upArrow ? -1 : 1)))
            if target != r { focus = rows[target][min(c, rows[target].count - 1)] }
        case .leftArrow: focus = rows[r][max(0, c - 1)]
        case .rightArrow: focus = rows[r][min(rows[r].count - 1, c + 1)]
        default:
            activate(current)
        }
        keyboard = true
        return .handled
    }

    /// What OK does on a control of the panel.
    private func activate(_ id: String) {
        func index(_ prefix: String) -> Int? { id.hasPrefix(prefix) ? Int(id.dropFirst(prefix.count)) : nil }
        if let i = index("list-"), lists.indices.contains(i) { toggle(lists[i]) }
        else if let i = index("dock-choice-"), dockChoices.indices.contains(i) { dockChoice = i; validationError = nil }
        else if let i = index("dock-"), sections.indices.contains(i), let choice {
            toggleSection(sections[i], for: choice)
        }
        else if id == "create" { creating.toggle(); validationError = nil; nameFocused = creating }
        else if id == "create-list-confirm" { createList() }
        else if id == "dock-forget-recent" { forgetRecent() }
        else if id == "dock-create-confirm" { createSection() }
        else if id == "dock-create" { toggleCreation(folder: false) }
        else if id == "dock-create-folder" { toggleCreation(folder: true) }
        else if id == "dock-parent" { cycleFolderParent() }
    }
    #endif
    #endif

    #if os(iOS)
    private var standard: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("Favoris et listes").font(.title2.bold())
            Text(item.name).font(.headline).lineLimit(3)
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    ForEach(lists) { preset in
                        Button { toggle(preset) } label: {
                            HStack(spacing: 12) {
                                Image(systemName: preset.itemIDs.contains(item.id) ? "checkmark.circle.fill" : "circle")
                                    .foregroundStyle(preset.itemIDs.contains(item.id) ? Color.cyan : Color.secondary)
                                Text(LocalizedStringKey(preset.name)).frame(maxWidth: .infinity, alignment: .leading)
                                if preset.isDefault { Image(systemName: "star.fill").foregroundStyle(.yellow) }
                            }.padding(12)
                        }.buttonStyle(.bordered)
                            .accessibilityValue(preset.itemIDs.contains(item.id) ? "Sélectionnée" : "Non sélectionnée")
                    }
                    Button {
                        creating.toggle(); validationError = nil
                        nameFocused = creating
                    } label: {
                        Label(creating ? "Annuler la nouvelle liste" : "Créer une nouvelle liste", systemImage: creating ? "minus.circle" : "plus.circle")
                    }.buttonStyle(.bordered)
                    if creating {
                        TextField("Nom de la nouvelle liste", text: $newName)
                            .fluxFieldStyle().focused($nameFocused).submitLabel(.done).onSubmit(createList)
                        Button("Créer", action: createList).buttonStyle(.bordered)
                        Text("Le contenu sera également ajouté à cette nouvelle liste.")
                            .font(.caption).foregroundStyle(.secondary)
                    }
                }.padding(.vertical, 4)
            }
            if let validationError { Text(LocalizedStringKey(validationError)).font(.callout).foregroundStyle(.orange) }
        }.padding(20)
            .onAppear { initialize() }
    }
    #endif


}

#if !os(iOS)
/// A control of the panel takes the remote of a television, and on a Mac
/// the keys that walk the panel.
private struct PanelFocus: ViewModifier {
    let focus: FocusState<String?>.Binding
    let id: String

    func body(content: Content) -> some View {
        #if os(tvOS)
        content.focused(focus, equals: id).fluxPointerTarget(id, focus)
        #else
        content.focusable().focused(focus, equals: id).focusEffectDisabled()
        #endif
    }
}

#endif
