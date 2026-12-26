import CoreImage
import SwiftUI
import AVKit

/// A single settings destination shared by Apple TV, iOS and Mac. Appearance
/// preferences are immediate; transport changes are drafted and applied explicitly.
/// On the Mac it is a screen of the window, reached from the dock, and it also
/// holds the sources; elsewhere it remains a sheet.
struct PlaybackSettingsView: View {
    /// What the Sources page shows in place of the saved sources.
    @FluxSetting(InterfaceLanguage.preferenceKey) private var interfaceLanguage = "system"
    #if os(tvOS)
    @Environment(\.scenePhase) private var scenePhase
    #endif
    enum SourceEditor: Hashable, Identifiable {
        case new, existing(IPTVSource)
        var id: String {
            switch self {
            case .new: "new"
            case .existing(let source): source.id.uuidString
            }
        }
    }
    enum Page: String, CaseIterable, Identifiable {
        case sources, appearance, graphics, dock, remote, video, network, audio, library, diagnostic
        var id: String { rawValue }
        var title: String {
            switch self {
            case .sources: "Sources"
            case .appearance: "Apparence"
            case .graphics: "Graphismes"
            case .dock: "Dock"
            case .remote: Self.remoteTitle
            case .video: "Vidéo"
            case .network: "Réseau"
            case .audio: "Audio et sous-titres"
            case .library: "Bibliothèque"
            case .diagnostic: "Diagnostic"
            }
        }
        var icon: String {
            switch self {
            case .sources: "square.stack"
            case .appearance: "paintpalette"
            case .graphics: "gauge.with.dots.needle.67percent"
            case .dock: "dock.rectangle"
            case .remote: Self.remoteIcon
            case .video: "play.rectangle"
            case .network: "wifi"
            case .audio: "speaker.wave.2"
            case .library: "books.vertical"
            case .diagnostic: "waveform.path.ecg"
            }
        }
        var tint: Color {
            switch self {
            case .sources: .mint
            case .appearance, .graphics, .dock, .remote: Color(red: 0.79, green: 0.73, blue: 1)
            case .video, .network, .audio: .cyan
            case .library, .diagnostic: Color(red: 0.68, green: 0.82, blue: 0.96)
            }
        }
        var subtitle: String {
            switch self {
            case .sources: "Vos abonnements et vos playlists."
            case .appearance: "Langue, sélection, thème, fonds, couleurs et fiches."
            case .graphics: "Qualité selon l’appareil, comme dans un jeu, et chacun de ses réglages."
            case .dock: "Emplacement, loupe, icônes, raccourcis et dossiers."
            case .remote: Self.remoteSubtitle
            case .video: "Moteur de lecture et déplacements dans la vidéo."
            case .network: "Compromis entre zapping et stabilité."
            case .audio: "Pistes du média en cours et volume."
            case .library: "Historique de lecture et confidentialité."
            case .diagnostic: "État du lecteur, sans adresse ni mot de passe."
            }
        }
        #if os(tvOS)
        private static let remoteTitle = "Télécommande"
        private static let remoteIcon = "appletvremote.gen4"
        private static let remoteSubtitle = "Profils, touches, mode classique ou souris et pointeur."
        #else
        private static let remoteTitle = "Télécommande"
        private static let remoteIcon = "keyboard"
        private static let remoteSubtitle = "Profils, touches du clavier et raccourcis."
        #endif
    }

    @ObservedObject var playback: PlaybackController
    var startAtDiagnostic = false
    /// Drawn in the window as a destination of the dock, not in a sheet.
    var inline = false
    /// Drawn above the picture during playback: glass panels that close, with
    /// the settings of the player only.
    var overPlayback = false
    var initialPage: Page? = nil
    var initialSourceEditor: SourceEditor? = nil
    var initialFolderID: String? = nil
    @State private var revealedFolder = false
    @FocusState private var folderAction: String?
    /// Shows or hides the on-screen remote of the catalogue.
    var remoteVisible: Binding<Bool>? = nil
    var expandsBesideDock = false
    /// Back and the home screen, at the top of the navigation column.
    var backTitle = "Retour"
    var goBack: (() -> Void)?
    var goHome: (() -> Void)?
    var navigationFocus: String?
    var close: () -> Void
    var sourceSaved: () -> Void = {}
    /// Opens the studio of the appearance over the whole window of a Mac.
    /// A television shows it over the settings, which take the remote back.
    var openStudio: ((StudioShelf) -> Void)? = nil
    /// Each new value hands the remote to the row of the page shown: a
    /// television enters the settings so from the bar, away from the screen.
    var pagesRequest = 0
    /// What closes the heading of the page, at its edge: the plan of the
    /// parts of the screen. "collision avec l'indicateur de zone" (David,
    /// 2/12): floating in the corner of the screen, it stood astride the
    /// edge of this window.
    var headingAccessory: AnyView? = nil

    @EnvironmentObject private var library: IPTVLibrary
    @State private var draft = PlaybackSettings()
    #if os(tvOS)
    @State private var sharedReportCode: CGImage?
    #endif
    @State private var sleepMinutes = 30
    @State private var sleepEpisodes = 1
    @State private var page: Page = .appearance
    @State private var sourceEditor: SourceEditor?
    @State private var removingSource: IPTVSource?
    @State private var personalSheet = false
    @State private var confirmingClear = false
    @State private var showingPrivacyPolicy = false
    @FluxSetting(FluxAppearance.glassKey) private var glass = FluxAppearance.richDefault
    @FluxSetting(FluxAppearance.motionKey) private var motion = FluxAppearance.motionDefault
    @FluxSetting(FluxAppearance.artworkKey) private var artwork = true
    @FluxSetting(TrailerFinder.enabledKey) private var onlineTrailers = true
    @FluxSetting(CatalogStore.refreshKey) private var listRefresh = "1"
    @FluxSetting(LiveTVPreviewDelay.storageKey) private var livePreviewDelay: LiveTVPreviewDelay = LiveTVPreviewDelay.platformDefault
    @FluxSetting(LiveTVPreviewDelay.automaticKey) private var automaticLivePreview = true
    @FluxSetting(MediaThemePreferences.cinemaKey) private var cinemaTheme: VideoClubTheme = .neo90
    @FluxSetting(MediaThemePreferences.seriesKey) private var seriesTheme: VideoClubTheme = .neo90
    @FluxSetting(MediaThemePreferences.tvKey) private var tvTheme: VideoClubTheme = .neo90
    @FluxSetting("fluxiptv.appearance.stage") private var stage: ProceduralCinema.Style = .orbit
    @FluxSetting("fluxiptv.remoteAppearance") private var remoteAppearance: RemoteAppearance = .black
    @FluxSetting(FluxDockPosition.storageKey) private var dockPosition: FluxDockPosition = .defaultValue
    @FluxSetting(FluxDockVisibility.storageKey) private var dockShown = FluxDockVisibility.defaultValue
    /// Showing or hiding the dock gives the catalogue the axis that goes
    /// with it (`CatalogScrollAxis.standard`), whatever its button chose.
    @FluxSetting(CatalogScrollAxis.storageKey) private var catalogAxisChoice: CatalogScrollAxis?
    /// The axis in use, chosen or not.
    private var shownScrollAxis: Binding<CatalogScrollAxis> {
        Binding(get: { catalogAxisChoice ?? .standard(dockShown: dockShown) }, set: { catalogAxisChoice = $0 })
    }
    @FluxSetting(FluxDockTheme.storageKey) private var dockTheme: FluxDockTheme = .defaultValue
    @FluxSetting(FluxDockThemeChoices.storageKey) private var spaceThemes = ""
    @FluxSetting(FluxBackdropChoices.storageKey) private var storedBackdrops = ""
    @FluxSetting(FluxThemeScope.storageKey) private var themeScope: FluxThemeScope = .defaultValue
    @FluxSetting(SelectionShade.storageKey) private var selectionShade: SelectionShade = SelectionShade.defaultValue
    @FluxSetting(SelectionColor.storageKey) private var selectionColor: SelectionColor = .defaultValue
    #if os(tvOS)
    @State private var studio: StudioShelf?
    /// The test card of the margins of the screen is shown.
    @State private var calibratingScreen = false
    #endif
    @FluxSetting(FluxDockItem.orderKey) private var dockOrder = ""
    #if os(tvOS)
    @FluxSetting(DockArrangement.tvOrderKey) private var dockSlots = ""
    #endif
    @FluxSetting(FluxDockZoom.storageKey) private var dockZoom: FluxDockZoom = .defaultValue
    @FluxSetting(FluxDockSelectionLook.storageKey) private var dockLook: FluxDockSelectionLook = .defaultValue
    @FluxSetting(DockShelf.resumeKey) private var dockShowsResume = true
    @FluxSetting(DockShelf.recentCountKey) private var dockRecentCount = DockShelf.recentCountDefault
    /// The section of the dock whose name is being changed, or that asks
    /// before it leaves with its shortcuts.
    @State private var renamingSection: String?
    @State private var sectionName = ""
    @State private var sectionNameInvalid = false
    @State private var confirmingSection: String?
    /// The folder whose icon is being chosen.
    @State private var pickingSymbol: String?
    @State private var creatingDockFolder = false
    /// The free key of The Movie Database: typed once, kept privately, never
    /// shown back in full. Without it the source stays off (David, 7/12).
    @State private var tmdbKeyDraft = ""
    @State private var tmdbKeyStored = false
    @State private var newFolderName = ""
    @State private var newFolderInvalid = false
    @FluxSetting(DeskBackBehavior.storageKey) private var backBehavior: DeskBackBehavior = .defaultValue
    @FluxSetting(CatalogOrder.storageKey) private var catalogueOrder: CatalogOrder = .provider
    @FluxSetting(FluxQualityPreset.automaticKey) private var automaticQuality = true
    @FluxSetting(FluxPanelGlint.storageKey) private var panelGlint: FluxPanelGlint = .defaultValue
    #if os(tvOS)
    @FluxSetting(FluxRemoteMode.storageKey) private var remoteMode: FluxRemoteMode = .defaultValue
    @FluxSetting(FluxRemoteMode.toggleKey) private var remoteToggles = FluxRemoteMode.toggleDefault
    @FluxSetting(ZapSlide.storageKey) private var zapSlide: ZapSlide = .defaultValue
    @FluxSetting(FluxPointerSpeed.storageKey) private var pointerSpeed: FluxPointerSpeed = .defaultValue
    @FluxSetting(FluxPointerSize.storageKey) private var pointerSize: FluxPointerSize = .defaultValue
    @FluxSetting(FluxPointerShape.storageKey) private var pointerShape: FluxPointerShape = .defaultValue
    @FluxSetting(FluxPointerAcceleration.storageKey) private var pointerAcceleration: FluxPointerAcceleration = .defaultValue
    @FluxSetting(FluxPointerColor.storageKey) private var pointerColor: FluxPointerColor = .defaultValue
    #endif
    #if os(tvOS)
    /// Page under the remote: walking the list shows each page at once.
    @FocusState private var focusedPage: Page?
    /// Back, Home or Fermer, at the top of the column: the pointer of the
    /// remote gives them the focus by their names. "mode pointeur
    /// impossible de cliquer sur precedent ou home" (David, 28/11): up to
    /// the 0.9.12 they had none for it.
    @FocusState private var headerFocus: String?
    #endif
    #if os(macOS)
    /// The keyboard of the window, which the screen gives to the settings.
    @Environment(DeskKeys.self) private var keys: DeskKeys?
    /// The field being typed in: it takes the keys as soon as it shows.
    @FocusState private var typing: String?
    #endif

    /// Sources and the dock belong to the screen drawn in the window; the
    /// remote and the keyboard, to a screen they walk, which a phone is not.
    private var pages: [Page] {
        Page.allCases.filter { destination in
            switch destination {
            case .sources: inline && !overPlayback
            case .dock: (inline || !Self.walked) && !overPlayback
            case .remote: !overPlayback
            default: true
            }
        }
    }
    #if os(tvOS)
    private static let walked = true
    private static let deviceSymbol = "appletv.fill"
    private static let resetKeysTitle = "Télécommande par défaut"
    private static let glintCaption = "Le panneau qui a la télécommande s’éclaire d’un liseré discret ; avec le reflet, une lueur le traverse quand on y entre, comme sur un widget de l’Apple TV."
    #else
    private static let walked = true
    private static let deviceSymbol = "desktopcomputer"
    private static let resetKeysTitle = "Clavier par défaut"
    private static let glintCaption = "Le panneau qui a le clavier s’éclaire d’un liseré discret ; avec le reflet, une lueur le traverse quand on y entre."
    #endif

    private var versionLabel: String {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
        let build = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? ""
        return "Dock IPTV \(version)\(build.isEmpty ? "" : " · build \(build)")"
    }

    var body: some View {
        Group {
            if library.personalProfile.isChild { PersonalLibraryPanel(library: library, playback: playback) }
            else if inline { inlineBody } else { sheetBody }
        }
        .onAppear {
            draft = playback.settings
            // The key is never shown back: only whether one is kept.
            tmdbKeyStored = TMDBKeyStore.read() != nil
            tmdbKeyDraft = ""
            if startAtDiagnostic { page = .diagnostic }
            else if let initialPage, pages.contains(initialPage) { page = initialPage }
            else if overPlayback { page = .video }
            else if inline { page = .sources }
            if inline { sourceEditor = initialSourceEditor }
            #if os(tvOS)
            if inline, initialFolderID == nil {
                // A destination opens with the remote in its content: here,
                // on the page that is shown.
                let shown = page
                Task { @MainActor in await Task.yield(); focusedPage = shown }
            }
            #endif
            #if os(macOS)
            // Opened from the keyboard, the settings take it on the row of
            // the page shown, as a television gives them the remote.
            if inline, let keys {
                keys.pageID = DeskKeys.pagePrefix + page.rawValue
                if keys.entering { keys.entering = false; keys.focus = keys.pageID }
            }
            #endif
        }
        #if os(macOS)
        .onChange(of: page) { _, shown in keys?.pageID = DeskKeys.pagePrefix + shown.rawValue }
        #endif
        // In the window the settings are saved as they are chosen: nothing is
        // lost by closing the panel, and nothing waits for a Save key.
        .onChange(of: draft) { _, value in
            if inline, value != playback.settings { playback.saveSettings(value, restart: false) }
        }
        #if os(tvOS)
        .onChange(of: focusedPage) { old, new in
            guard let new else { return }
            // Coming back from the content, the remote lands on the page in
            // use, not on the nearest row: that row would replace the page.
            // The pointer lands where it rests.
            if old == nil, new != page, !FluxPointerState.shared.isPointing(at: Self.pointerID(new)) { focusedPage = page; return }
            if new != page { page = new; sourceEditor = nil; removingSource = nil }
        }
        .onChange(of: pagesRequest) { _, _ in focusedPage = page }
        #endif
        #if os(tvOS)
        .fullScreenCover(item: $sourceEditor) { editor in
            AddSourceSheet(existing: edited(editor), onSaved: { sourceEditor = nil; sourceSaved() })
                .environmentObject(library)
                .signNames()
        }
        // Closed, the studio gives the remote back to the key that opened it.
        // It covers the whole screen with a pointer of its own.
        .fullScreenCover(item: $studio) { shelf in
            FluxRemoteHost {
                AppearanceStudio(shelf: shelf, kind: library.contentKind) { studio = nil }
            }
        }
        #endif
        #if os(tvOS)
        // The test card of the margins fills the whole picture, edges included.
        .fullScreenCover(isPresented: $calibratingScreen) { ScreenCalibrationView { calibratingScreen = false } }
        .fullScreenCover(isPresented: $showingPrivacyPolicy) { FluxPrivacyPolicy().signNames().presentationBackground(.clear) }
        #else
        .fluxSheet(isPresented: $showingPrivacyPolicy) { FluxPrivacyPolicy() }
        #endif
        .fluxDecision(confirmingClear ? FluxDecision(id: "clear-history", title: InterfaceLanguage.text("Effacer les positions de reprise ?"), choices: [
            .init("clear", InterfaceLanguage.text("Effacer"), role: .destructive) { playback.clearHistory() },
            .init("cancel", InterfaceLanguage.text("Annuler"), role: .cancel)
        ]) : nil) { _ in confirmingClear = false }
    }

    private var sheetBody: some View {
        GeometryReader { geo in
            let wide = geo.size.width >= 740
            VStack(alignment: .leading, spacing: Desk.pt(14)) {
                HStack {
                    VStack(alignment: .leading, spacing: Desk.pt(4)) {
                        Text("Réglages").font(Desk.font(.largeTitle, .bold))
                        Text(versionLabel + "  " + InterfaceLanguage.text("·  Centre de contrôle")).font(Desk.font(.caption)).foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button(action: close) { FluxSign("xmark", "Fermer") }.buttonStyle(.bordered)
                }
                if wide {
                    HStack(alignment: .top, spacing: Desk.pt(22)) {
                        VStack(alignment: .leading, spacing: Desk.pt(8)) {
                            ForEach(pages) { destination in pageButton(destination) }
                            Spacer(minLength: 0)
                        }.frame(width: Desk.pt(230))
                        ScrollView { settingsContent.frame(maxWidth: .infinity, alignment: .leading).padding(Desk.pt(12)) }.id(page)
                    }
                } else {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: Desk.pt(6)) { ForEach(pages) { destination in pageButton(destination) } }
                    }
                    ScrollView { settingsContent.frame(maxWidth: .infinity, alignment: .leading).padding(Desk.pt(8)) }.id(page)
                }
                if draft != playback.settings { saveBar }
            }
            .padding(Desk.pt(24)).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .fluxWindow(radius: Desk.pt(26))
        }
        #if os(macOS)
        .frame(minWidth: Desk.pt(850), minHeight: Desk.pt(610))
        #endif
    }

    /// The same navigation column as the catalogue, then one panel of content.
    private var inlineBody: some View {
        FluxGlassGroup {
            HStack(alignment: .top, spacing: Desk.pt(18)) {
                VStack(alignment: .leading, spacing: Desk.pt(12)) {
                    navigationHeading
                    ScrollView {
                        VStack(alignment: .leading, spacing: Desk.pt(5)) {
                            ForEach(pages) { destination in
                                let show = { page = destination; sourceEditor = nil; removingSource = nil }
                                Button(action: show) {
                                    navigationRow(destination)
                                }
                                .buttonStyle(DeskFocusStyle(radius: Desk.tv(13), stationary: true))
                                #if os(tvOS)
                                .focused($focusedPage, equals: destination)
                                .fluxPointerTarget(destination, id: Self.pointerID(destination), $focusedPage)
                                #endif
                                .accessibilityIdentifier("settings-page-\(destination.rawValue)")
                                #if os(tvOS) && FLUX_CATALOG_UI_TESTING
                                .background(TVCatalogControlFrameProbe(identifier: "settings-page-\(destination.rawValue)").allowsHitTesting(false))
                                #endif
                                .accessibilityValue(page == destination ? "Sélectionné" : "")
                                // The keyboard of a Mac shows each page as it walks the column.
                                .deskTarget(DeskKeys.pagePrefix + destination.rawValue, follows: true, perform: show)
                                .overlay(alignment: .top) {
                                    if destination != pages.first && [.appearance, .video, .library].contains(destination) {
                                        Divider().padding(.horizontal, Desk.tv(12)).offset(y: -Desk.pt(3))
                                            .allowsHitTesting(false)
                                    }
                                }
                            }
                        }
                        // The row under the remote or the keyboard grows a
                        // little, ring included: the room around the rows
                        // keeps it whole inside the column, which clipped
                        // its sides (David's television, 26/11).
                        .padding(.vertical, Desk.pt(4)).padding(.horizontal, Desk.pt(5))
                    }
                    Text(versionLabel).font(Desk.font(.caption2).monospacedDigit()).foregroundStyle(.white.opacity(0.68))
                        .padding(.horizontal, Desk.pt(10)).padding(.bottom, Desk.pt(2))
                }
                .padding(Desk.tv(13)).frame(width: navigationWidth)
                .frame(maxHeight: .infinity, alignment: .top)
                .fluxWindow(radius: Desk.pt(25))
                #if os(tvOS)
                .focusSection()
                #endif

                VStack(alignment: .leading, spacing: 0) {
                    pageHeading
                    ScrollViewReader { proxy in
                        ScrollView {
                            pointerScope {
                                settingsContent
                                    .frame(maxWidth: Desk.pt(960), alignment: .leading)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .padding(.horizontal, Desk.pt(26)).padding(.top, Desk.pt(10))
                                    .padding(.bottom, Desk.pt(24))
                            }
                        }
                        // The page stops at the edges of its window. On an
                        // Apple TV HD in Fluide, under tvOS 26, its sections
                        // went on below the window, down to the foot of the
                        // screen (photo of David, 28/11). Across, the room
                        // keeps whole a key that grows under the remote.
                        .mask { Rectangle().padding(.horizontal, -Desk.pt(40)) }
                        #if os(macOS)
                        // The control that the keyboard reaches comes into view.
                        .onAppear { keys?.scroll = { id in withAnimation(.easeOut(duration: 0.18)) { proxy.scrollTo(id) } } }
                        #endif
                        .task(id: initialFolderID) {
                            guard page == .dock, !revealedFolder, let id = initialFolderID,
                                  library.visibleDockShelf.section(id: id) != nil else { return }
                            await Task.yield()
                            guard !Task.isCancelled else { return }
                            proxy.scrollTo("folder-row-" + id, anchor: .center)
                            await Task.yield()
                            guard !Task.isCancelled else { return }
                            folderAction = id
                            #if os(macOS)
                            keys?.entering = false
                            keys?.focus = "action-rename-" + id
                            #endif
                            revealedFolder = true
                        }
                    }.id(page)
                    if playback.restartPending { restartBar.padding(Desk.pt(14)) }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .clipShape(RoundedRectangle(cornerRadius: Desk.pt(27), style: .continuous))
                .fluxWindow(radius: Desk.pt(27))
                #if os(tvOS)
                // Right from any page enters its content, wherever it starts.
                .focusSection()
                #endif
            }
        }
        #if os(macOS)
        // Where each control stands, for the arrows of the keyboard.
        .coordinateSpace(name: DeskKeys.space)
        .onPreferenceChange(DeskTargetFrames.self) { frames in keys?.update(frames) }
        #endif
        .padding(.horizontal, expandsBesideDock ? 0 : Desk.pt(24))
        #if !os(tvOS)
        .controlSize(.large)
        #endif
    }

    private func navigationRow(_ destination: Page) -> some View {
        let selected = page == destination
        let shape = RoundedRectangle(cornerRadius: Desk.tv(13), style: .continuous)
        return HStack(spacing: Desk.tv(12)) {
            Image(systemName: destination.icon)
                .font(LiveTVScopeLabel.font(17, .callout, .semibold))
                .foregroundStyle(destination.tint)
                .frame(width: Desk.tv(24))
                .background {
                    RoundedRectangle(cornerRadius: Desk.tv(8), style: .continuous)
                        .fill(destination.tint.opacity(selected ? 0.22 : 0.11))
                        .frame(width: Desk.tv(31), height: Desk.tv(31))
                }
                .accessibilityHidden(true)
            Text(LocalizedStringKey(destination.title))
                .font(LiveTVScopeLabel.font(20, .callout, selected ? .bold : .regular))
                .lineLimit(2).frame(maxWidth: .infinity, alignment: .leading)
            if selected {
                Image(systemName: "chevron.forward").font(LiveTVScopeLabel.font(14, .caption, .bold))
                    .foregroundStyle(destination.tint).accessibilityHidden(true)
            }
        }
        .padding(.horizontal, Desk.tv(12)).padding(.vertical, Desk.tv(13))
        .background(selected ? destination.tint.opacity(0.15) : Color.clear, in: shape)
        .contentShape(shape)
    }

    private var pageHeading: some View {
        let tile = RoundedRectangle(cornerRadius: Desk.pt(13), style: .continuous)
        return HStack(spacing: Desk.pt(14)) {
            Image(systemName: page.icon)
                .font(Desk.font(.title2, .semibold)).foregroundStyle(page.tint)
                .frame(width: Desk.pt(50), height: Desk.pt(50))
                .background(page.tint.opacity(0.13), in: tile)
                .overlay { tile.strokeBorder(page.tint.opacity(0.36), lineWidth: 1) }
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: Desk.pt(3)) {
                Text(LocalizedStringKey(page.title)).font(Desk.font(.largeTitle, .bold))
                    .accessibilityAddTraits(.isHeader)
                Text(LocalizedStringKey(page.subtitle)).font(Desk.font(.callout))
                    .foregroundStyle(.white.opacity(0.82)).fixedSize(horizontal: false, vertical: true)
            }
            if let headingAccessory {
                Spacer(minLength: Desk.pt(14))
                headingAccessory
            }
        }
        .padding(.horizontal, Desk.pt(26)).padding(.top, Desk.pt(20)).padding(.bottom, Desk.pt(10))
        .frame(maxWidth: .infinity, alignment: .leading)
        .background {
            LinearGradient(colors: [page.tint.opacity(0.12), .clear], startPoint: .leading, endPoint: .trailing)
        }
        .overlay(alignment: .bottom) { Divider().allowsHitTesting(false) }
    }

    @ViewBuilder private var navigationHeading: some View {
        #if os(macOS) || os(tvOS)
        if overPlayback {
            DeskColumnHeader(title: "RÉGLAGES", close: close, systemFocus: headerFocusBinding)
        } else if let goBack, let goHome {
            DeskColumnHeader(title: "RÉGLAGES", backTitle: backTitle, back: goBack, home: goHome, focusedID: navigationFocus, systemFocus: headerFocusBinding)
        } else { plainNavigationHeading }
        #else
        plainNavigationHeading
        #endif
    }
    #if os(macOS) || os(tvOS)
    /// The focus of the keys at the top of the column, for the pointer of a
    /// television; the keyboard of a Mac reaches them through the screen.
    private var headerFocusBinding: FocusState<String?>.Binding? {
        #if os(tvOS)
        $headerFocus
        #else
        nil
        #endif
    }
    #endif
    private var plainNavigationHeading: some View {
        Label("RÉGLAGES", systemImage: "gearshape")
            .font(Desk.font(.caption, .semibold)).tracking(1.5).foregroundStyle(.secondary)
            .padding(.horizontal, Desk.pt(10)).padding(.top, Desk.pt(4))
    }

    /// The settings are saved as they are chosen. Those the engine reads when
    /// it opens a stream wait for the next one, or for this key.
    private var restartBar: some View {
        HStack(spacing: Desk.pt(12)) {
            Label("Enregistré. Ce flux garde ses réglages d’ouverture jusqu’à sa relance.", systemImage: "checkmark.circle.fill")
                .font(Desk.font(.callout)).foregroundStyle(.white.opacity(0.86))
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: Desk.pt(8))
            settingsKey("Relancer le flux", symbol: "arrow.clockwise", prominent: true) { playback.retry(preferred: nil); close() }
                .accessibilityIdentifier("settings-restart")
        }
        .padding(Desk.pt(12)).modifier(SettingsCard())
    }

    private func chooseLanguage(_ code: String) {
        interfaceLanguage = code
        // The application names the libraries that fill themselves.
        library.rebuildAutoLists()
    }

    /// A key of the settings, which the keyboard of a Mac reaches as the pointer does.
    private func settingsKey(_ title: String, symbol: String, role: ButtonRole? = nil, prominent: Bool = false,
                             action: @escaping () -> Void) -> some View {
        Button(role: role, action: action) {
            Label(LocalizedStringKey(title), systemImage: symbol)
        }
        .deskKey(prominent: prominent)
        .deskTarget("key-\(title)", perform: action)
    }

    private var saveBar: some View {
        let bar = HStack {
            Button { draft = playback.settings } label: { FluxSign("arrow.uturn.backward", "Annuler les changements") }
                .buttonStyle(.borderedProminent).tint(FluxActionColor.cancel).foregroundStyle(.black)
            Spacer()
            if playback.playingItem != nil {
                Button { playback.saveSettings(draft, restart: true); close() } label: { FluxSign("arrow.clockwise", "Appliquer et relancer") }
                    .buttonStyle(.bordered).tint(FluxActionColor.confirm)
            }
            Button { playback.saveSettings(draft, restart: false) } label: { FluxSign("checkmark", "Enregistrer") }
                .buttonStyle(.borderedProminent).tint(FluxActionColor.confirm).foregroundStyle(.black)
        }.padding(Desk.pt(12))
        return Group {
            // Inside a glass panel the bar stays translucent.
            if inline { bar.modifier(SettingsCard()) } else { bar.fluxWindow(radius: Desk.pt(16)) }
        }
    }

    private func pageButton(_ destination: Page) -> some View {
        Button { page = destination } label: {
            Label(LocalizedStringKey(destination.title), systemImage: destination.icon)
                .font(Desk.font(.body, page == destination ? .semibold : .regular)).lineLimit(1).minimumScaleFactor(0.85)
                .frame(maxWidth: .infinity, alignment: .leading).padding(Desk.pt(12))
                .background(.white.opacity(page == destination ? 0.20 : 0.035), in: RoundedRectangle(cornerRadius: Desk.pt(14)))
                .overlay(RoundedRectangle(cornerRadius: Desk.pt(14)).strokeBorder(.white.opacity(page == destination ? 0.30 : 0.06), lineWidth: 1))
        }.buttonStyle(.plain)
    }

    private func section<V: View>(_ name: String, _ detail: String, @ViewBuilder content: () -> V) -> some View {
        let card = VStack(alignment: .leading, spacing: Desk.pt(Self.walked ? 13 : 16)) {
            VStack(alignment: .leading, spacing: Desk.pt(4)) {
                Text(LocalizedStringKey(name)).font(Desk.font(.title2, .bold)).accessibilityAddTraits(.isHeader)
                Text(LocalizedStringKey(detail)).font(Desk.font(.callout)).foregroundStyle(.white.opacity(0.80))
                    .fixedSize(horizontal: false, vertical: true)
            }
            Divider()
            content()
        }.font(Desk.font(.body)).padding(Desk.pt(18)).frame(maxWidth: .infinity, alignment: .leading)
        return Group {
            if inline { card.modifier(SettingsCard()) } else { card.fluxWindow(radius: Desk.pt(20)) }
        }
    }

    /// On a television a plain line takes the remote, and the page scrolls
    /// down to it: « la section « Licences » est coupée en bas du panneau et
    /// la page ne défile pas (ses lignes de texte ne prennent pas la
    /// sélection) » (David, 10/12). On the other screens a line stays what
    /// it is.
    private func reachable<T: View>(_ view: T) -> some View {
        #if os(tvOS)
        view.fluxReachableLine()
        #else
        view
        #endif
    }

    #if os(tvOS)
    /// The name the pointer of the remote knows a row of the column by.
    static func pointerID(_ destination: Page) -> String { "settings-page-" + destination.rawValue }
    #endif

    /// The content of a page, whose controls the pointer of a television
    /// reaches by their names, and which it scrolls by pushing its edges.
    @ViewBuilder private func pointerScope<V: View>(@ViewBuilder _ content: () -> V) -> some View {
        #if os(tvOS)
        DeskPointerScope(suspended: library.synchronization != nil || library.alertMessage != nil) { content() }.fluxPointerPage()
        #else
        content()
        #endif
    }

    private var settingsContent: some View {
        VStack(alignment: .leading, spacing: Desk.pt(16)) {
            switch page {
            case .sources:
                sourcesSettings
            case .appearance:
                appearanceSettings
            case .graphics:
                graphicsSettings
            case .dock:
                dockSettings
            case .remote:
                remoteSettings
            case .video:
                if playback.playingItem != nil { sleepSection }
                section("Lecture et décodage", "Choisissez le moteur, le décodage et les déplacements dans la vidéo.") {
                    #if os(macOS) && !FLUX_MAC_VLC
                    Label("AVPlayer natif · mode sécurisé", systemImage: "shield.checkered")
                    Text("Cette compilation utilise le lecteur Apple.").font(Desk.font(.caption)).foregroundStyle(.secondary)
                    #else
                    DeskChoice(title: "Moteur de lecture", options: PlaybackSettings.Engine.allCases.map { ($0, $0.title) },
                               selection: $draft.engine)
                    Text("Le moteur choisi ouvre chaque chaîne, film ou épisode en premier. S’il échoue ou n’en tire que le son, l’autre prend le relais.")
                        .font(Desk.font(.caption)).foregroundStyle(.secondary)
                    DeskToggle(title: "Décodage matériel VLC (si disponible)", isOn: $draft.hardware)
                    #endif
                    choice("Saut avant / arrière", value: $draft.skipSeconds, values: [5, 10, 15, 30, 60, 120], unit: "s")
                    DeskToggle(title: "Proposer de reprendre les films et les épisodes", isOn: Binding(get: { playback.resumeEnabled }, set: { playback.setResumeEnabled($0) }))
                    DeskToggle(title: "Enchaîner les épisodes", isOn: Binding(get: { playback.nextEpisodeEnabled }, set: { playback.setNextEpisodeEnabled($0) }))
                    #if os(tvOS)
                    DeskToggle(title: "Améliorer les films et séries en basse définition", isOn: $draft.enhanceVideo)
                        .accessibilityIdentifier("settings-enhance-video")
                    Text("Sur les vidéos SDR compatibles, le lecteur Apple agrandit et accentue les détails. VLC ajuste le contraste et les couleurs. L’effet se coupe si la lecture ralentit.")
                        .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    DeskToggle(title: "Adapter l’écran à la vidéo", isOn: $draft.displayMatching)
                    Text("Quand « Adapter au contenu » est activé dans les réglages de l’Apple TV, l’écran prend la cadence de la chaîne, du film ou de l’épisode, et la plage dynamique (HDR, Dolby Vision) de ceux que lit le lecteur Apple.")
                        .font(Desk.font(.caption)).foregroundStyle(.secondary)
                    // Read again on the way back from those settings.
                    if scenePhase == .active, !PlaybackController.matchesContent {
                        Text("« Adapter au contenu » est désactivé sur cette Apple TV : une chaîne à 25 ou 50 images par seconde saccade sur un écran à 60 Hz.")
                            .font(Desk.font(.caption)).foregroundStyle(.orange).fixedSize(horizontal: false, vertical: true)
                    }
                    #endif
                    DeskChoice(title: InterfaceLanguage.text("Tampon du direct"),
                               options: [(15, InterfaceLanguage.text("15 min")), (0, InterfaceLanguage.text("Illimité"))],
                               selection: $draft.liveBufferMinutes)
                    // The two last lines of the page take the remote too:
                    // below the last choice, nothing else could be reached
                    // (David, 10/12).
                    reachable(Text("La durée disponible dépend du flux et de l’espace disponible sur l’appareil.")
                        .font(Desk.font(.caption)).foregroundStyle(.secondary))
                    reachable(Text("Le format et les codecs du fournisseur déterminent les possibilités de lecture.").font(Desk.font(.caption)).foregroundStyle(.secondary))
                }
            case .network:
                section("Profils réseau", "Ajustez le compromis entre zapping et stabilité.") {
                    ForEach(PlaybackSettings.Profile.allCases, id: \.self) { profile in
                        let apply = {
                            let old = draft
                            draft = profile.settings
                            draft.liveBufferMinutes = old.liveBufferMinutes
                            draft.engine = old.engine; draft.hardware = old.hardware; draft.skipSeconds = old.skipSeconds
                            draft.bitrateMbps = old.bitrateMbps; draft.nativeWait = old.nativeWait; draft.reconnectLive = old.reconnectLive
                            draft.reconnectOnDemand = old.reconnectOnDemand
                            draft.languagePolicy = old.languagePolicy
                            draft.displayMatching = old.displayMatching
                            draft.enhanceVideo = old.enhanceVideo
                        }
                        Button(action: apply) { Label(LocalizedStringKey(profile.title), systemImage: "slider.horizontal.3") }
                            .deskKey()
                            .deskTarget("profile-\(profile.title)", perform: apply)
                    }
                    choice("Cache réseau", value: $draft.cacheMS, values: [250, 500, 700, 1000, 1500, 2500, 5000, 10000, 15000], unit: "ms")
                    choice("Délai d’ouverture", value: $draft.timeout, values: [5, 10, 12, 15, 20, 30, 40, 60, 90], unit: "s")
                    DeskToggle(title: "Reconnexion du direct", isOn: $draft.reconnectLive)
                    DeskToggle(title: "Reconnexion des films et épisodes", isOn: $draft.reconnectOnDemand)
                    choice("Détection d’interruption", value: $draft.stallTimeout, values: [5, 10, 12, 15, 20, 30, 60, 90], unit: "s").disabled(!draft.reconnectLive && !draft.reconnectOnDemand)
                    choice("Tentatives", value: $draft.retries, values: Array(0...5), unit: "").disabled(!draft.reconnectLive && !draft.reconnectOnDemand)
                    choice("Débit maximal Apple (adaptatif)", value: $draft.bitrateMbps, values: [0, 1, 2, 4, 8, 15, 25, 50, 100], unit: "Mbit/s")
                    DeskToggle(title: "Apple : privilégier la stabilité", isOn: $draft.nativeWait)
                }
            case .audio:
                trackLanguageSection
                section("Pistes du flux", "Ces choix s’appliquent tout de suite au média en cours, quel que soit le moteur.") {
                    if playback.playingItem == nil {
                        reachable(Text("Lancez une vidéo pour choisir ses pistes.").font(Desk.font(.body)).foregroundStyle(.secondary))
                    } else {
                        trackList("Audio", tracks: playback.audioTracks, off: false,
                                  empty: "Ce flux n’annonce pas ses pistes audio.") { id in
                            if let id { playback.selectAudioTrack(id) }
                        }
                        trackList("Sous-titres", tracks: playback.subtitleTracks, off: playback.subtitlesCanBeOff,
                                  empty: "Ce flux n’annonce aucun sous-titre.") { playback.selectSubtitleTrack($0) }
                    }
                    #if !os(tvOS)
                    HStack {
                        Text("Volume")
                        Slider(value: Binding(get: { playback.localVolume }, set: { playback.setVolume($0) }), in: 0...1)
                            .accessibilityLabel("Volume")
                        Button { playback.toggleMute() } label: {
                            Label(playback.muted ? "Rétablir le son" : "Sourdine",
                                  systemImage: playback.muted ? "speaker.wave.2" : "speaker.slash")
                        }
                        .deskKey()
                            .deskTarget("key-mute") { playback.toggleMute() }
                    }
                    #endif
                }
            case .library:
                settingsKey(personalText("Ma bibliothèque", "My library"), symbol: "person.2") { personalSheet = true }
                    .onChange(of: library.personalDestination?.id) { _, id in if id != nil { personalSheet = false } }
            .fluxSheet(isPresented: $personalSheet) { PersonalLibraryPanel(library: library, playback: playback) }
                section("Défilement du catalogue", "Choisissez le sens de la grille continue. Le titre sélectionné reste visible.") {
                    DeskChoice(title: InterfaceLanguage.text("Défilement du catalogue"), options: CatalogScrollAxis.allCases.map { ($0, InterfaceLanguage.text($0.title)) },
                               selection: shownScrollAxis)
                }
                section("Catégories de la colonne", "Celles du fournisseur, ou les films et les séries rassemblés par lettre, année, genre, note ou date d’ajout. Un titre sans cette information attend dans un groupe à part.") {
                    CatalogGroupingChoices(ordersAlways: true)
                }
                section("Ordre des titres", "La liste du fournisseur, les titres de A à Z, les plus récents d’abord quand le fournisseur les date, les dernières années ou les mieux notés d’abord.") {
                    DeskChoice(title: InterfaceLanguage.text("Ordre des titres"), options: CatalogOrder.allCases.map { ($0, InterfaceLanguage.text($0.title)) },
                               selection: $catalogueOrder)
                }
                section("Jaquettes et résumés gardés", "Ils s’affichent sans attendre, même quand le fournisseur ne répond pas, et suivent la liste à chaque mise à jour.") {
                    ReserveSettings(library: library, preparation: library.preparation)
                }
                section("Historique et confidentialité", "Les listes et les positions restent sur votre appareil.") {
                    Text("\(playback.history.entries.count) positions enregistrées")
                    DeskToggle(title: "Reprise automatique", isOn: Binding(get: { playback.resumeEnabled }, set: { playback.setResumeEnabled($0) }))
                    settingsKey("Effacer l’historique", symbol: "trash", role: .destructive) { confirmingClear = true }
                    Text("Les identifiants restent dans le stockage choisi pour chaque source. Les sources et les favoris ne sont pas supprimés par cette action.").font(Desk.font(.caption)).foregroundStyle(.secondary)
                    settingsKey(InterfaceLanguage.text("Politique de confidentialité"), symbol: "hand.raised") { showingPrivacyPolicy = true }
                        .accessibilityIdentifier("settings-privacy-policy")
                }
            case .diagnostic:
                #if os(macOS) && canImport(Sparkle) && !FLUX_APP_STORE
                FluxMacUpdateButton()
                #elseif os(tvOS) && !FLUX_APP_STORE
                FluxManualUpdateButton()
                #endif
                section("État du lecteur", "Aucune adresse de flux ni aucun mot de passe ne sont affichés ici.") {
                    // Without a stream the chosen setting is told; the engine
                    // of the player is told only for a stream in course
                    // (David, 10/12). Every line takes the remote on a
                    // television, and the page scrolls down to it.
                    if playback.playingItem == nil {
                        reachable(Label("Moteur choisi : \(playback.settings.engine.title)", systemImage: "play.rectangle"))
                            .accessibilityIdentifier("settings-diagnostic-engine")
                    } else {
                        reachable(Label("Moteur : \(playback.engine.title)", systemImage: "play.rectangle"))
                            .accessibilityIdentifier("settings-diagnostic-engine")
                    }
                    reachable(Text("Reconnexions : \(playback.reconnectCount)"))
                    reachable(Text(LocalizedStringKey(playback.attemptLabel.isEmpty ? "Aucun flux en cours" : playback.attemptLabel)).foregroundStyle(.secondary))
                    if let error = playback.playbackError { reachable(Text(LocalizedStringKey(error)).foregroundStyle(.orange)) }
                    if playback.recoveryMode {
                        reachable(Label("Session VLC précédente non terminée : le lecteur Apple passe en premier", systemImage: "shield.lefthalf.filled").foregroundStyle(.orange))
                        settingsKey("Effacer le marqueur de récupération", symbol: "arrow.counterclockwise") { playback.resumeNormalMode() }
                    } else {
                        reachable(Label("Mode normal", systemImage: "checkmark.circle"))
                    }
                    ForEach(playback.availableFallbacks) { option in
                        settingsKey(InterfaceLanguage.format("Essayer %@", option.name), symbol: "play.rectangle") { playback.playFallback(option.id); close() }
                    }
                    if playback.playingItem != nil {
                        #if os(tvOS)
                        if playback.canResyncVideo {
                            settingsKey("Recaler l’image et le son", symbol: "arrow.triangle.2.circlepath") { playback.resyncVideo(); close() }
                                .accessibilityIdentifier("settings-diagnostic-video-resync")
                        }
                        #endif
                        settingsKey("Réessayer le flux", symbol: "arrow.clockwise") { playback.retry(); close() }
                        if let other = playback.otherEngine {
                            settingsKey(other == .vlc ? "Pas d’image ? Essayer avec VLC" : "Essayer avec le lecteur Apple", symbol: "arrow.triangle.2.circlepath") { playback.tryOtherEngine(); close() }
                                .accessibilityIdentifier("settings-diagnostic-other-engine")
                        }
                    }
                    #if os(macOS)
                    Text("Si l’app se ferme brutalement, conservez le rapport de crash macOS (.ips) pour identifier la cause exacte.").font(Desk.font(.caption)).foregroundStyle(.secondary)
                    #endif
                }
                reportSection
                section("Licences", "Les composants libres que contient l’application, et l’adresse de leur code.") {
                    #if !os(macOS) || FLUX_MAC_VLC
                    licenceRow("VLCKit", "LGPL 2.1 · lecture des flux", "code.videolan.org/videolan/VLCKit")
                    #endif
                    licenceRow("TVmaze", "Données de l’API · CC BY-SA 4.0", "www.tvmaze.com/api#licensing")
                    licenceRow("Internet Archive", "Bandes-annonces de sa collection de films", "archive.org/details/movie_trailers")
                    licenceRow("iTunes Store", "Extraits de films de sa boutique en ligne", "itunes.apple.com")
                    licenceRow("Wikidata", "Titre original et langue des films, CC0", "wikidata.org")
                    reachable(Text("VLCKit est un composant séparé que sa licence permet de remplacer. Les icônes, les fonds et les thèmes sont dessinés pour l’application.")
                        .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true))
                        .accessibilityIdentifier("settings-diagnostic-licences-end")
                }
            }
        }
    }

    private var sleepSection: some View {
        section("Minuterie", "La durée continue en pause. L’arrêt par épisodes suit la série en cours.") {
            if let deadline = playback.sleepTimer.deadline {
                reachable(Text("Arrêt à \(deadline.formatted(date: .omitted, time: .shortened))"))
            } else if let remaining = playback.sleepTimer.episodesRemaining {
                reachable(Text("Épisodes restants : \(remaining)"))
            }
            choice("Durée", value: $sleepMinutes, values: [5, 10, 15, 20, 30, 45, 60, 90, 120, 180], unit: "min")
            settingsKey("Arrêter après cette durée", symbol: "timer") { playback.setSleepMinutes(sleepMinutes) }
            if playback.playingItem?.kind == .series {
                choice("Épisodes", value: $sleepEpisodes, values: Array(1...20), unit: "")
                settingsKey("Arrêter après ces épisodes", symbol: "list.number") { playback.setSleepEpisodes(sleepEpisodes) }
            }
            if playback.sleepTimer.isActive {
                settingsKey("Annuler la minuterie", symbol: "xmark") { playback.cancelSleepTimer() }
            }
        }
    }

    private var trackLanguageSection: some View {
        let options = [("", InterfaceLanguage.text("Automatique")), ("fr", "Français"), ("en", "English"), ("de", "Deutsch"), ("es", "Español"), ("it", "Italiano"), ("pt", "Português"), ("ja", "日本語")]
        let subtitles: [(PlaybackLanguagePolicy.Subtitles, String)] = [
            (.remembered, InterfaceLanguage.text("Automatique")), (.off, InterfaceLanguage.text("Désactivés")),
            (.preferred, InterfaceLanguage.text("Langue préférée")), (.forced, InterfaceLanguage.text("Sous-titres forcés"))
        ]
        return section("Préférences de pistes", "Les choix effectués dans le lecteur sont prioritaires.") {
            DeskChoice(title: InterfaceLanguage.text("Langue audio"), options: options, selection: Binding(
                get: { draft.languagePolicy.audioLanguages.first ?? "" },
                set: { draft.languagePolicy.audioLanguages = $0.isEmpty ? [] : [$0] }))
            DeskChoice(title: InterfaceLanguage.text("Sous-titres"), options: subtitles, selection: $draft.languagePolicy.subtitles)
            DeskChoice(title: InterfaceLanguage.text("Langue des sous-titres"), options: options, selection: Binding(
                get: { draft.languagePolicy.subtitleLanguage ?? "" },
                set: { draft.languagePolicy.subtitleLanguage = $0.isEmpty ? nil : $0 }))
        }
    }

    /// What the stream in course does, or the last one, then the ones before it:
    /// enough to tell a server that cuts from a device or a screen that does not follow.
    @ViewBuilder private var reportSection: some View {
        section("Mesures de lecture", "La lecture en cours, ou la dernière.") {
            // They go on while the page is read.
            TimelineView(.periodic(from: .now, by: 2)) { _ in
                let report = playback.diagnosticReport()
                VStack(alignment: .leading, spacing: Desk.pt(Self.walked ? 13 : 16)) {
                    if report.openedAt == nil {
                        reachable(Text("Lisez une chaîne ou un film : ses mesures s’affichent ici.").foregroundStyle(.secondary))
                    } else {
                        ForEach(report.findings, id: \.self) { finding in
                            reachable(Label { Text(verbatim: advice(finding, report)).fixedSize(horizontal: false, vertical: true) }
                                      icon: { Image(systemName: finding.settled ? "checkmark.circle" : "exclamationmark.triangle") }
                                .foregroundStyle(finding.settled ? .white : .orange))
                                .accessibilityIdentifier("settings-diagnostic-" + finding.rawValue)
                        }
                        if report.findings.isEmpty, report.tells, report.state != .failed {
                            reachable(Label("Lecture régulière.", systemImage: "checkmark.circle"))
                        }
                        ForEach(measures(report), id: \.0) { row in
                            reachable(Text(verbatim: InterfaceLanguage.text(row.0) + " · " + row.1))
                        }
                    }
                }
            }
            #if os(tvOS)
            settingsKey("Exporter le diagnostic", symbol: "square.and.arrow.up") {
                if sharedReportCode != nil { sharedReportCode = nil }
                else if let filter = CIFilter(name: "CIQRCodeGenerator") { sharedReportCode = reportCode(playback.diagnosticReport(), filter: filter) }
            }
            .accessibilityIdentifier("settings-diagnostic-export")
            if let code = sharedReportCode {
                Image(decorative: code, scale: 1).interpolation(.none).resizable()
                    .frame(width: 350, height: 350).padding(24).background(.white)
                    .accessibilityLabel("Code QR du diagnostic")
            }
            #else
            ShareLink(item: playback.diagnosticReport().json()) { Label("Exporter le diagnostic", systemImage: "square.and.arrow.up") }
                .deskKey()
            #endif
        }
        let shown = playback.diagnosticReport().openedAt
        let before = playback.journal.reports.filter { $0.openedAt != shown }
        if !before.isEmpty {
            section("Lectures précédentes", "Les dernières sur cet appareil, sans titre ni adresse.") {
                ForEach(Array(before.enumerated()), id: \.element.openedAt) { index, report in
                    reachable(VStack(alignment: .leading, spacing: Desk.pt(3)) {
                        Text(verbatim: heading(report))
                        Text(verbatim: summary(report)).font(Desk.font(.callout))
                            .foregroundStyle(report.findings.allSatisfy(\.settled) ? Color.white.opacity(0.7) : .orange)
                    }.accessibilityElement(children: .combine))
                    .accessibilityIdentifier("settings-diagnostic-earlier-\(index)")
                }
            }
        }
    }

    private func advice(_ finding: PlaybackReport.Finding, _ report: PlaybackReport) -> String {
        switch finding {
        case .waited: return InterfaceLanguage.text("L’image a attendu la suite du flux : le serveur ou la connexion coupe, ou ne suit pas.")
        case .cutUnseen: return InterfaceLanguage.text("Le serveur a coupé la connexion, sans arrêt à l’image.")
        case .soundOnly: return InterfaceLanguage.text("Le lecteur Apple n’en tirait que le son : VLC l’a remplacé.")
        case .behind: return InterfaceLanguage.text("L’appareil perd des images : cette version est trop lourde pour lui. Essayez-en une plus légère.")
        case .uneven:
            var remedy = "Dans les réglages de l’Apple TV, ouvrez Vidéo et audio, puis Adapter au contenu, et activez « Adapter à la fréquence d’images »."
            #if os(tvOS)
            if scenePhase == .active, PlaybackController.matchesContent {
                remedy = "Dans les réglages de l’Apple TV › Vidéo et audio › Adapter au contenu, vérifiez « Adapter à la fréquence d’images ». Si c’est déjà activé, l’écran n’a pas suivi."
            }
            #endif
            if !playback.settings.displayMatching { remedy = "Activez « Adapter l’écran à la vidéo » dans Réglages › Vidéo." }
            return InterfaceLanguage.format("L’écran se rafraîchit %@ fois par seconde pour une vidéo à %@ images : les mouvements saccadent.",
                                            String(report.screenRate ?? 0), decimal(report.frameRate ?? 0)) + " " + InterfaceLanguage.text(remedy)
        }
    }

    private var chosenLocale: Locale {
        Locale(identifier: InterfaceLanguage.current)
    }
    /// 25 stays 25; 29.97 says so.
    private func decimal(_ value: Double, digits: Int = 2) -> String {
        value.formatted(.number.precision(.fractionLength(0...digits)).locale(chosenLocale))
    }
    private func frozen(_ report: PlaybackReport) -> String {
        guard let times = report.freezes, times > 0 else { return InterfaceLanguage.text("jamais") }
        return InterfaceLanguage.format("%@ fois, %@ s", String(times), decimal(Double(report.frozenMS ?? 0) / 1000, digits: 0))
    }

    /// Only what has been measured.
    private func measures(_ report: PlaybackReport) -> [(String, String)] {
        var rows: [(String, String)] = []
        if let time = report.firstPictureMS { rows.append(("Première image", decimal(Double(time) / 1000, digits: 1) + " s")) }
        #if os(tvOS)
        if let count = report.videoResyncs { rows.append(("Recalages vidéo", String(count))) }
        if let enhanced = report.videoEnhanced {
            rows.append(("Amélioration de l’image", InterfaceLanguage.text(enhanced ? "Active" : "Image d’origine")))
        }
        if let width = report.width, let height = report.height {
            rows.append(("Résolution de la vidéo", "\(width) × \(height)"))
            // The report may be from an earlier session. Label the screen as current.
            let screen = UIScreen.main
            let size = screen.currentMode?.size ?? screen.nativeBounds.size
            if size.width > 0, size.height > 0 {
                rows.append(("Affichage tvOS actuel", "\(Int(size.width)) × \(Int(size.height))"))
            }
        }
        #else
        if let width = report.width, let height = report.height { rows.append(("Résolution", "\(width) × \(height)")) }
        #endif
        if let rate = report.frameRate {
            let screen = report.screenRate.map { " · " + InterfaceLanguage.format("écran à %@ Hz", String($0)) } ?? ""
            rows.append(("Cadence", InterfaceLanguage.format("%@ images par seconde", decimal(rate)) + screen))
        }
        if let rate = report.observedBitrate { rows.append(("Débit observé", decimal(Double(rate) / 1_000_000, digits: 1) + " Mbit/s")) }
        if let time = report.bufferMS { rows.append(("Tampon disponible", decimal(Double(time) / 1000, digits: 1) + " s")) }
        if let joins = report.joins { rows.append(("Coupures recollées", String(joins))) }
        if report.freezes != nil { rows.append(("Image figée", frozen(report))) }
        if let count = report.displayedFrames { rows.append(("Images affichées", count.formatted(.number.locale(chosenLocale)))) }
        if let count = report.droppedFrames { rows.append(("Images perdues", count.formatted(.number.locale(chosenLocale)))) }
        return rows
    }

    /// When, what kind, with which engine, and for how long.
    private func heading(_ report: PlaybackReport) -> String {
        var parts: [String] = []
        if let opened = report.openedAt {
            let today = Calendar.current.isDateInToday(opened)
            parts.append(opened.formatted(Date.FormatStyle(date: today ? .omitted : .abbreviated, time: .shortened).locale(chosenLocale)))
        }
        parts.append(InterfaceLanguage.text(report.live ? "Direct" : "À la demande"))
        parts.append(report.engine == .vlc ? "VLC" : "Apple AVPlayer")
        if let width = report.width, let height = report.height { parts.append("\(width) × \(height)") }
        if let rate = report.frameRate { parts.append(InterfaceLanguage.format("%@ images par seconde", decimal(rate))) }
        let time = report.openSeconds ?? 0
        let units: Set<Duration.UnitsFormatStyle.Unit> = time < 60 ? [.seconds] : [.hours, .minutes]
        parts.append(Duration.seconds(time).formatted(.units(allowed: units, width: .abbreviated).locale(chosenLocale)))
        return parts.joined(separator: " · ")
    }
    private func summary(_ report: PlaybackReport) -> String {
        var parts: [String] = []
        func add(_ name: String, _ value: String) { parts.append(InterfaceLanguage.text(name) + " : " + value) }
        if let joins = report.joins, joins > 0 { add("Coupures recollées", String(joins)) }
        if (report.freezes ?? 0) > 0 { add("Image figée", frozen(report)) }
        if report.reconnects > 0 { add("Reconnexions", String(report.reconnects)) }
        if report.findings.contains(.soundOnly) { add("Lecteur Apple", InterfaceLanguage.text("son seul")) }
        if report.findings.contains(.behind), let lost = report.droppedFrames { add("Images perdues", lost.formatted(.number.locale(chosenLocale))) }
        if report.findings.contains(.uneven), let screen = report.screenRate { add("Cadence", InterfaceLanguage.format("écran à %@ Hz", String(screen))) }
        return parts.isEmpty ? InterfaceLanguage.text("Lecture régulière.") : parts.joined(separator: " · ")
    }

    #if os(tvOS)
    private func reportCode(_ report: PlaybackReport, filter: CIFilter) -> CGImage? {
        filter.setValue(Data(report.json().utf8), forKey: "inputMessage")
        guard let output = filter.outputImage else { return nil }
        return CIContext().createCGImage(output, from: output.extent)
    }
    #endif

    // MARK: Sources

    private func kindTitle(_ kind: IPTVSourceKind) -> String {
        switch kind {
        case .xtream: "Xtream Codes"
        case .m3uURL: "Lien M3U"
        case .m3uFile: "Fichier M3U"
        }
    }
    private func counted(_ count: Int, _ one: String, _ many: String) -> String {
        "\(count.formatted()) \(InterfaceLanguage.text(count == 1 ? one : many).localizedLowercase)"
    }
    private func summary(_ source: IPTVSource, active: Bool) -> String {
        var parts = [InterfaceLanguage.text(kindTitle(source.kind))]
        if active && library.isLoading { parts.append(InterfaceLanguage.text("Chargement…")) }
        if let counts = source.catalogTotals {
            if let value = counts[IPTVMediaKind.live.rawValue] { parts.append(counted(value, "chaîne", "chaînes")) }
            if let value = counts[IPTVMediaKind.movie.rawValue] { parts.append(counted(value, "Film", "Films")) }
            if let value = counts[IPTVMediaKind.series.rawValue] { parts.append(counted(value, "série", "séries")) }
        }
        return parts.joined(separator: "  ·  ")
    }
    /// The subscription as its provider told it when the list was read: until
    /// when, and how many screens at once, as on the page.
    private func subscriptionTerms(_ source: IPTVSource) -> String? {
        guard let told = source.subscription else { return nil }
        var terms: [String] = []
        if let end = told.expires {
            let code = InterfaceLanguage.current
            let day = end.formatted(Date.FormatStyle(date: .long, time: .omitted).locale(Locale(identifier: code)))
            terms.append(InterfaceLanguage.format("Abonnement jusqu’au %@", day))
        }
        if let screens = told.connections { terms.append(InterfaceLanguage.format("Écrans en même temps : %@", String(screens))) }
        if told.isTrial == true { terms.append(InterfaceLanguage.text("Essai")) }
        return terms.isEmpty ? nil : terms.joined(separator: "  ·  ")
    }
    private func edited(_ editor: SourceEditor) -> IPTVSource? {
        if case .existing(let source) = editor { return source }
        return nil
    }

    /// The same width as the navigation column of the catalogue: 330 points
    /// of a television since the 0.9.18, 410 before.
    private var navigationWidth: CGFloat {
        Desk.tv(330)
    }
    /// On a television the form of a source is a screen of its own.
    private var sourceFormCovers: Bool {
        #if os(tvOS)
        true
        #else
        false
        #endif
    }

    private var sourcesSettings: some View {
        VStack(alignment: .leading, spacing: Desk.pt(14)) {
            if let editor = sourceEditor, !sourceFormCovers {
                Button { sourceEditor = nil } label: {
                    Label("Toutes les sources", systemImage: "chevron.left")
                        .font(Desk.font(.callout, .semibold))
                        .padding(.horizontal, Desk.pt(15)).padding(.vertical, Desk.pt(10))
                        .background(.white.opacity(0.09), in: Capsule())
                        .contentShape(Capsule())
                }.buttonStyle(DeskFocusStyle(radius: Desk.pt(22))).accessibilityIdentifier("settings-sources-back")
                .deskTarget("sources-back") { sourceEditor = nil }
                AddSourceSheet(existing: edited(editor), onSaved: { sourceEditor = nil; sourceSaved() },
                               inlineClose: { sourceEditor = nil })
                    .environmentObject(library)
                    .id(editor)
                    .modifier(SettingsCard())
            } else {
                if library.sources.isEmpty {
                    Text("Aucune source pour l’instant. Ajoutez votre abonnement ou votre playlist pour retrouver vos chaînes, films et séries.")
                        .font(Desk.font(.title3)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                ForEach(library.sources) { source in sourceCard(source) }
                if library.selectedSource != nil { listUpdate }
                Button { sourceEditor = .new; removingSource = nil } label: {
                    let shape = RoundedRectangle(cornerRadius: Desk.pt(20), style: .continuous)
                    HStack(spacing: Desk.pt(16)) {
                        Image(systemName: "plus").font(Desk.system(24, .semibold)).foregroundStyle(.cyan)
                            .frame(width: Desk.pt(58), height: Desk.pt(58))
                            .background(Color.cyan.opacity(0.18), in: RoundedRectangle(cornerRadius: Desk.pt(16), style: .continuous))
                        VStack(alignment: .leading, spacing: Desk.pt(4)) {
                            Text("Ajouter une source").font(Desk.font(.title3, .semibold))
                            Text("Xtream Codes, lien M3U ou fichier M3U").font(Desk.font(.callout)).foregroundStyle(.secondary)
                        }
                        Spacer(minLength: Desk.pt(8))
                        Image(systemName: "chevron.right").font(Desk.font(.headline)).foregroundStyle(.secondary)
                    }
                    .padding(Desk.pt(16)).frame(maxWidth: .infinity, alignment: .leading)
                    .background(.white.opacity(0.045), in: shape)
                    .overlay(shape.strokeBorder(style: StrokeStyle(lineWidth: 1.2, dash: [7, 6])).foregroundStyle(.white.opacity(0.28)).allowsHitTesting(false))
                    .contentShape(shape)
                }.buttonStyle(DeskFocusStyle(radius: Desk.pt(20))).accessibilityIdentifier("settings-add-source")
                .deskTarget("sources-add") { sourceEditor = .new; removingSource = nil }
                reachable(Label("Les identifiants restent sur cet appareil, dans le stockage choisi pour chaque source.", systemImage: "lock.shield")
                    .font(Desk.font(.caption)).foregroundStyle(.secondary).padding(.top, Desk.pt(4)))
            }
        }
        .task(id: library.selectedSourceID) { await library.backfillSourceCounts() }
    }

    /// "mise à jour playlist on doit pouvoir choisir fréquence, 1j 3j manuel" (David, 2/12).
    /// The guide has no setting any more (David, 7/12) : it is always read. A file has no
    /// provider to read again: no card.
    @ViewBuilder private var listUpdate: some View {
        if sourceHasProvider {
            section("Mise à jour de la liste", "La liste reste sur l’appareil et s’ouvre sans attendre. Dock IPTV la relit chez le fournisseur à son ouverture, quand ce délai est passé, ou avec Actualiser.") {
                DeskChoice(title: "Fréquence", options: [("launch", "À chaque démarrage"), ("1", "1 jour"), ("3", "3 jours"), ("manual", "Manuelle")],
                           selection: Binding(get: { CatalogStore.choice(listRefresh) }, set: { listRefresh = $0 }))
                if let fetched = library.listFetched {
                    Text(verbatim: InterfaceLanguage.format("Dernière mise à jour : %@.", IPTVLibrary.listDay(fetched)))
                        .font(Desk.font(.caption)).foregroundStyle(.secondary)
                }
                // « même chemin que Actualiser » (David, 7/12) : the list of the source on screen
                // is asked again at its provider, whatever is kept of it on the device.
                settingsKey("Mettre à jour maintenant", symbol: "arrow.clockwise") { library.reloadSelected() }
                    .disabled(library.isLoading)
            }
        }
    }

    private var sourceHasProvider: Bool {
        #if FLUX_CATALOG_UI_TESTING
        // The catalogue of the bench is a file, by rule; this scenario shows the card of a provider.
        if ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] == "settings-list" { return true }
        #endif
        return library.selectedSource?.kind != .m3uFile
    }

    private func sourceCard(_ source: IPTVSource) -> some View {
        let active = source.id == library.selectedSourceID
        let shape = RoundedRectangle(cornerRadius: Desk.pt(20), style: .continuous)
        return HStack(alignment: .center, spacing: Desk.pt(16)) {
            Image(systemName: source.symbol).font(Desk.system(26, .medium))
                .foregroundStyle(active ? Color.cyan : .white.opacity(0.85))
                .frame(width: Desk.pt(58), height: Desk.pt(58))
                .background((active ? Color.cyan : .white).opacity(active ? 0.18 : 0.07), in: RoundedRectangle(cornerRadius: Desk.pt(16), style: .continuous))
            VStack(alignment: .leading, spacing: Desk.pt(5)) {
                HStack(spacing: Desk.pt(10)) {
                    Text(source.name).font(Desk.font(.title3, .semibold)).lineLimit(1)
                    if active {
                        Text("ACTIVE").font(Desk.system(10, .bold)).tracking(1.2)
                            .padding(.horizontal, Desk.pt(8)).padding(.vertical, Desk.pt(4))
                            .foregroundStyle(.cyan).background(Color.cyan.opacity(0.20), in: Capsule())
                    }
                }
                Text(summary(source, active: active)).font(Desk.font(.callout)).foregroundStyle(.secondary).lineLimit(2)
                if let terms = subscriptionTerms(source) {
                    Text(verbatim: terms).font(Desk.font(.callout)).foregroundStyle(.secondary).lineLimit(1).minimumScaleFactor(0.75)
                        .accessibilityIdentifier("source-subscription")
                }
                if active, let issue = library.credentialIssue {
                    Label(LocalizedStringKey(issue), systemImage: "exclamationmark.triangle.fill").font(Desk.font(.caption)).foregroundStyle(.orange)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: Desk.pt(12))
            let key = source.id.uuidString
            if removingSource?.id == source.id {
                Text("Supprimer cette source ?").font(Desk.font(.callout, .semibold))
                actionButton("Annuler", icon: "xmark", key: "keep-\(key)") { removingSource = nil }
                actionButton("Supprimer", icon: "trash", tint: .red, key: "remove-\(key)") { library.removeSource(source); removingSource = nil }
            } else {
                if active {
                    actionButton("Actualiser", icon: "arrow.clockwise", key: "reload-\(key)") { library.reloadSelected() }.disabled(library.isLoading)
                } else {
                    actionButton("Utiliser", icon: "checkmark.circle", tint: .cyan, key: "use-\(key)") { Task { await library.selectSource(source.id) } }
                }
                #if os(macOS)
                actionButton("Modifier", icon: "pencil", key: "edit-\(key)") { sourceEditor = .existing(source) }
                #else
                if source.kind != .m3uFile { actionButton("Modifier", icon: "pencil", key: "edit-\(key)") { sourceEditor = .existing(source) } }
                #endif
                actionButton("Supprimer", icon: "trash", key: "ask-\(key)") { removingSource = source }
            }
        }
        .padding(Desk.pt(16)).frame(maxWidth: .infinity, alignment: .leading)
        .background(.black.opacity(active ? 0.30 : 0.20), in: shape)
        .overlay(shape.strokeBorder(active ? Color.cyan.opacity(0.55) : .white.opacity(0.09), lineWidth: active ? 1.5 : 1).allowsHitTesting(false))
        #if os(tvOS)
        // Its keys stand at the far side of the card: Up from what is under
        // it found none of them, and left the page for the dock.
        .focusSection()
        #endif
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("settings-source-\(source.id.uuidString)")
    }

    /// `key` names the button for the keyboard of a Mac where its title
    /// repeats on the page.
    /// A key of signs (David, 19/12 : « juste des logos et symbole faciles a comprendre ») : its name is read
    /// aloud, is the tip of the Mac and is written under the key a television has chosen.
    private func actionButton(_ title: String, icon: String, tint: Color? = nil, key: String? = nil,
                              action: @escaping () -> Void) -> some View {
        let shape = RoundedRectangle(cornerRadius: Desk.pt(13), style: .continuous)
        let tint = tint ?? (icon == "xmark" ? FluxActionColor.cancel : (icon == "checkmark" ? FluxActionColor.confirm : nil))
        return Button(action: action) {
            Image(systemName: icon)
            .font(Desk.font(.callout, .semibold)).lineLimit(1)
            .frame(minWidth: Desk.pt(20))
            .padding(.horizontal, 13).padding(.vertical, Desk.pt(11))
            .foregroundStyle(tint ?? .white)
            .background((tint ?? .white).opacity(tint == nil ? 0.09 : 0.18), in: shape)
            .overlay(shape.strokeBorder((tint ?? .white).opacity(0.22), lineWidth: 1).allowsHitTesting(false))
            .contentShape(shape)
            .signName(Text(LocalizedStringKey(title)), id: "action-\(key ?? title)")
        }.buttonStyle(DeskFocusStyle(radius: Desk.pt(13))).accessibilityLabel(LocalizedStringKey(title))
        .deskTarget("action-\(key ?? title)", perform: action)
    }

    // MARK: Dock

    private var dockSettings: some View {
        VStack(alignment: .leading, spacing: Desk.pt(16)) {
            section("Emplacement", "Au-dessus ou en dessous de la colonne de navigation, le dock affiche ses raccourcis et laisse toute la hauteur au catalogue. Vous pouvez aussi le placer sur un bord de l’écran. Sur l’accueil, il reste en bas.") {
                DeskToggle(title: "Afficher le dock sur les écrans",
                           isOn: Binding(get: { dockShown }, set: { dockShown = $0; catalogAxisChoice = nil }))
                Text(dockShown
                     ? "Masqué, il laisse toute la fenêtre aux écrans : Retour et Accueil passent en haut de leur colonne, et l’accueil garde son dock pour aller partout."
                     : "Les écrans prennent toute la fenêtre ; Retour et Accueil sont en haut de leur colonne. L’accueil garde son dock pour aller partout.")
                    .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                LazyVGrid(columns: [GridItem(.adaptive(minimum: Desk.pt(142)), spacing: Desk.pt(12))], spacing: Desk.pt(12)) {
                    ForEach(FluxDockPosition.allCases) { choice in positionTile(choice) }
                }
                // Where a bar that is not shown would stand does not matter.
                .disabled(!dockShown).opacity(dockShown ? 1 : 0.4)
            }
            section("Loupe et sélection", "L’icône sous la télécommande, le clavier ou le pointeur grandit, et ses voisines un peu moins.") {
                DeskChoice(title: "Agrandissement", options: FluxDockZoom.allCases.map { ($0, $0.title) }, selection: $dockZoom)
                DeskChoice(title: "Icône sélectionnée", options: FluxDockSelectionLook.allCases.map { ($0, $0.title) },
                           selection: $dockLook)
                Text(LocalizedStringKey(lookCaption(dockLook))).font(Desk.font(.caption)).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            #if os(tvOS)
            let instruction = "Maintenez OK sur une icône du dock, puis déplacez-la avec les flèches. OK enregistre sa position et Retour annule le déplacement."
            #else
            let instruction = "Glissez une icône dans le dock pour la déplacer, ou utilisez les flèches."
            #endif
            section("Icônes", instruction) {
                let order = FluxDockItem.order(from: dockOrder)
                ForEach(Array(order.enumerated()), id: \.element) { index, item in
                    HStack(spacing: Desk.pt(14)) {
                        Image(systemName: item.symbol).font(Desk.system(18, .medium))
                            .foregroundStyle(item.tint).frame(width: Desk.pt(38), height: Desk.pt(38))
                            .background(item.tint.opacity(0.16), in: RoundedRectangle(cornerRadius: Desk.pt(11), style: .continuous))
                        Text(LocalizedStringKey(item.title)).font(Desk.font(.body, .medium))
                        Spacer(minLength: Desk.pt(8))
                        actionButton(InterfaceLanguage.format("Avancer %@", InterfaceLanguage.text(item.title)), icon: "chevron.up",
                                     key: "Avancer \(item.title)") {
                            dockOrder = FluxDockItem.stored(FluxDockItem.moving(item, to: index - 1, in: order))
                        }.disabled(index == 0).opacity(index == 0 ? 0.35 : 1)
                        actionButton(InterfaceLanguage.format("Reculer %@", InterfaceLanguage.text(item.title)), icon: "chevron.down",
                                     key: "Reculer \(item.title)") {
                            dockOrder = FluxDockItem.stored(FluxDockItem.moving(item, to: index + 1, in: order))
                        }.disabled(index == order.count - 1).opacity(index == order.count - 1 ? 0.35 : 1)
                    }
                }
                // The theme has its own key on Apparence since the 0.9.16.
                settingsKey("Dock par défaut", symbol: "arrow.uturn.backward") {
                    dockPosition = .defaultValue; dockShown = FluxDockVisibility.defaultValue; catalogAxisChoice = nil
                    dockOrder = ""; dockZoom = .defaultValue; dockLook = .defaultValue
                    #if os(tvOS)
                    dockSlots = ""
                    #endif
                }
            }
            section("Raccourcis et dossiers", "Une chaîne, un film, une série, une saison ou un épisode se gardent dans le dock depuis « Favoris, listes et dock » : l’étoile d’un titre, ou un appui long sur lui. Une section s’y tient à part, entre deux séparateurs. Un dossier y est une seule icône, qui s’ouvre en éventail ; il peut en contenir d’autres, et porter l’icône de votre choix. Une liste de favoris y devient aussi un dossier, depuis son écran.") {
                DeskToggle(title: "Afficher la vidéo en cours", isOn: $dockShowsResume)
                DeskChoice(title: "Derniers titres regardés", options: DockShelf.recentCounts.map { ($0, $0 == 0 ? "Aucun" : String($0)) },
                           selection: $dockRecentCount)
                ForEach(library.visibleDockShelf.tree, id: \.section.id) { node in dockSectionRows(node.section, depth: node.depth) }
                newDockFolderRow
                ForEach(library.visibleDockShelf.stacks.compactMap { library.presets.list(id: $0) }) { list in
                    HStack(spacing: Desk.pt(12)) {
                        Image(systemName: "folder.fill").font(Desk.system(16, .medium))
                            .foregroundStyle(FluxDockItem.favorites.tint).frame(width: Desk.pt(38), height: Desk.pt(38))
                            .background(FluxDockItem.favorites.tint.opacity(0.16), in: RoundedRectangle(cornerRadius: Desk.pt(11), style: .continuous))
                        VStack(alignment: .leading, spacing: Desk.pt(2)) {
                            Text(list.name).font(Desk.font(.body, .semibold)).lineLimit(1)
                            Text(verbatim: [InterfaceLanguage.text("Dossier"), InterfaceLanguage.text(list.kind.frenchTitle),
                                            InterfaceLanguage.format(list.itemIDs.count == 1 ? "%lld titre" : "%lld titres", list.itemIDs.count)]
                                .joined(separator: " · "))
                                .font(Desk.font(.caption)).foregroundStyle(.secondary)
                        }
                        Spacer(minLength: Desk.pt(8))
                        actionButton(InterfaceLanguage.format("Retirer le dossier %@ du dock", list.name), icon: "minus.circle", key: "stack-\(list.id)") {
                            library.setDockStack(list.id, shown: false)
                        }
                    }
                }
            }
            section("Bibliothèques automatiques", "Les listes des derniers visionnages et des titres à reprendre figurent dans les catalogues et dans Favoris. Vous pouvez les ajouter au dock.") {
                let chosen = library.autoShelves
                DeskChoice(title: "Titres dans chacune", options: AutoShelves.counts.map { ($0, String($0)) },
                           selection: Binding(get: { chosen.count }, set: { count in
                               var next = library.autoShelves
                               next.count = count
                               library.setAutoShelves(next)
                           }))
                ForEach(AutoShelf.allCases) { shelf in
                    DeskChoice(title: shelf.title, options: AutoShelves.Place.allCases.map { ($0, $0.title) },
                               selection: Binding(get: { chosen.place(of: shelf) }, set: { place in
                                   var next = library.autoShelves
                                   next.put(shelf, place)
                                   library.setAutoShelves(next)
                               }))
                }
                settingsKey("Bibliothèques par défaut", symbol: "arrow.uturn.backward") { library.setAutoShelves(AutoShelves()) }
            }
        }
    }

    private func lookCaption(_ look: FluxDockSelectionLook) -> String {
        switch look {
        case .ring: "Un contour blanc, comme la sélection de l’Apple TV."
        case .halo: "Un halo de la couleur de l’icône, sans contour."
        case .lift: "L’icône se soulève au-dessus de son ombre, sans contour."
        }
    }

    /// An empty folder, made here: titles are put in it from their lists.
    @ViewBuilder private var newDockFolderRow: some View {
        if creatingDockFolder {
            HStack(spacing: Desk.pt(12)) {
                Image(systemName: "folder.badge.plus").font(Desk.system(16, .medium))
                    .foregroundStyle(FluxDockItem.favorites.tint).frame(width: Desk.pt(38), height: Desk.pt(38))
                    .background(FluxDockItem.favorites.tint.opacity(0.16), in: RoundedRectangle(cornerRadius: Desk.pt(11), style: .continuous))
                TextField("Nom du dossier", text: $newFolderName)
                    .textFieldStyle(.plain).font(Desk.font(.body))
                    .onSubmit { createDockFolder() }
                    .padding(.horizontal, Desk.pt(12)).padding(.vertical, Desk.pt(8))
                    .background(.black.opacity(0.25), in: RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous))
                    .overlay {
                        RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous)
                            .strokeBorder(newFolderInvalid ? Color.orange : .white.opacity(0.12), lineWidth: 1)
                    }
                    .accessibilityIdentifier("settings-dock-folder-name")
                    #if os(macOS)
                    // The name is typed at once; Escape gives up, as Annuler.
                    .focused($typing, equals: "new-folder")
                    .onAppear { Task { @MainActor in await Task.yield(); typing = "new-folder" } }
                    .onExitCommand { endFolderCreation() }
                    #endif
                    .deskTarget("field-new-folder") { typeIn("new-folder") }
                actionButton("Créer le dossier", icon: "checkmark", key: "new-folder-create") { createDockFolder() }
                actionButton("Annuler", icon: "xmark", key: "new-folder-cancel") { endFolderCreation() }
            }
        } else {
            actionButton("Créer un dossier du dock", icon: "folder.badge.plus", key: "new-folder") {
                newFolderName = ""; newFolderInvalid = false; creatingDockFolder = true
            }
            .accessibilityIdentifier("settings-dock-new-folder")
        }
    }

    private func createDockFolder() {
        if library.createDockSection(name: newFolderName, folded: true) != nil { endFolderCreation() }
        else { newFolderInvalid = true }
    }
    /// The row of the new folder closes; the keyboard returns to its key.
    private func endFolderCreation() {
        creatingDockFolder = false; newFolderInvalid = false
        returnKeys(to: "action-new-folder")
    }
    /// The keyboard of a Mac types in a field of the settings.
    private func typeIn(_ field: String) {
        #if os(macOS)
        typing = field
        #endif
    }

    /// The free key of The Movie Database, kept in the private storage of the
    /// application and never shown back. Without it the source stays off; with
    /// it, the trailers a film files under its number are asked of TMDB, in
    /// the language of the application first, then that of the film (David,
    /// 7/12: « je veux les bandes annonces dans leur version originale si pas
    /// disponible en version de la langue configurée »).
    @ViewBuilder private var tmdbKeyRow: some View {
        HStack(spacing: Desk.pt(10)) {
            Image(systemName: "key.fill").font(Desk.system(14, .medium))
                .foregroundStyle(tmdbKeyStored ? Color.cyan : Color.secondary).frame(width: Desk.pt(26))
            TextField("Clé API The Movie Database (TMDB)", text: $tmdbKeyDraft)
                .textFieldStyle(.plain).font(Desk.font(.body))
                .onSubmit { saveTMDBKey() }
                .padding(.horizontal, Desk.pt(12)).padding(.vertical, Desk.pt(8))
                .background(.black.opacity(0.25), in: RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous))
                .overlay {
                    RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous)
                        .strokeBorder(tmdbKeyStored ? Color.cyan.opacity(0.45) : .white.opacity(0.12), lineWidth: 1)
                }
                .accessibilityIdentifier("settings-tmdb-key")
                .accessibilityLabel(LocalizedStringKey(tmdbKeyStored ? "Clé TMDB enregistrée" : "Clé API The Movie Database"))
                #if os(macOS)
                .focused($typing, equals: "tmdb-key")
                #endif
                .deskTarget("field-tmdb-key") { typeIn("tmdb-key") }
            actionButton("Enregistrer", icon: "checkmark", key: "tmdb-key-save") { saveTMDBKey() }
            if tmdbKeyStored {
                actionButton("Effacer", icon: "xmark", key: "tmdb-key-clear") { clearTMDBKey() }
            }
        }
    }

    private func saveTMDBKey() {
        TMDBKeyStore.save(tmdbKeyDraft)
        tmdbKeyStored = TMDBKeyStore.read() != nil
        tmdbKeyDraft = ""
    }

    private func clearTMDBKey() {
        TMDBKeyStore.delete()
        tmdbKeyStored = false
        tmdbKeyDraft = ""
    }

    /// Where a folder may go from where it is: the bar, then each folder
    /// that can take it. OK on its key moves it to the next one.
    private func moveDockFolder(_ part: DockSection) {
        let shelf = library.visibleDockShelf
        let places: [String?] = [nil] + shelf.tree.filter { $0.section.isFolder }.map { Optional($0.section.id) }
        let start = places.firstIndex(of: part.parentID) ?? 0
        for step in 1..<max(2, places.count) {
            let place = places[(start + step) % places.count]
            if place != part.parentID, library.moveDockSection(part.id, into: place) { return }
        }
    }

    /// A section or a folder of the dock: its name, which can be changed,
    /// what it keeps for the source in use, and for a folder its place
    /// and its icon.
    @ViewBuilder private func dockSectionRows(_ part: DockSection, depth: Int = 0) -> some View {
        let shown = part.shortcuts.filter { $0.sourceID == library.selectedSourceID }
        let inside = library.visibleDockShelf.folders(in: part.id).count
        // The section kept by default bears the name the app gave it.
        let name = part.isDefault ? InterfaceLanguage.text(part.name) : part.name
        let tint = part.isFolder ? FluxDockItem.favorites.tint : Color.white.opacity(0.85)
        HStack(spacing: Desk.pt(12)) {
            Image(systemName: part.isFolder ? (part.symbol ?? "folder.fill") : "dock.rectangle").font(Desk.system(16, .medium))
                .foregroundStyle(tint).frame(width: Desk.pt(38), height: Desk.pt(38))
                .background(tint.opacity(part.isFolder ? 0.16 : 0.12), in: RoundedRectangle(cornerRadius: Desk.pt(11), style: .continuous))
            if renamingSection == part.id {
                TextField(part.isFolder ? "Nom du dossier" : "Nom de la section", text: $sectionName)
                    .textFieldStyle(.plain).font(Desk.font(.body))
                    .onSubmit { renameDockSection(part) }
                    .padding(.horizontal, Desk.pt(12)).padding(.vertical, Desk.pt(8))
                    .background(.black.opacity(0.25), in: RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous))
                    .overlay {
                        RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous)
                            .strokeBorder(sectionNameInvalid ? Color.orange : .white.opacity(0.12), lineWidth: 1)
                    }
                    .accessibilityIdentifier("settings-dock-section-name")
                    #if os(macOS)
                    .focused($typing, equals: "rename-\(part.id)")
                    .onAppear { Task { @MainActor in await Task.yield(); typing = "rename-\(part.id)" } }
                    .onExitCommand { endRenaming(part) }
                    #endif
                    .deskTarget("field-rename-\(part.id)") { typeIn("rename-\(part.id)") }
                actionButton("Enregistrer le nom", icon: "checkmark", key: "rename-save-\(part.id)") { renameDockSection(part) }
                actionButton("Annuler", icon: "xmark", key: "rename-cancel-\(part.id)") { endRenaming(part) }
            } else {
                VStack(alignment: .leading, spacing: Desk.pt(2)) {
                    Text(name).font(Desk.font(.body, .semibold)).lineLimit(1)
                    Text(sectionSummary(part, shortcuts: shown.count, folders: inside))
                        .font(Desk.font(.caption)).foregroundStyle(.secondary)
                }
                Spacer(minLength: Desk.pt(8))
                if confirmingSection == part.id {
                    actionButton("Garder", icon: "xmark", key: "keep-\(part.id)") { confirmingSection = nil }
                    actionButton(part.isFolder ? (inside > 0 ? "Supprimer le dossier et ceux qu’il contient" : "Supprimer le dossier") : "Supprimer la section",
                                 icon: "trash", tint: .red, key: "delete-\(part.id)") {
                        library.deleteDockSection(part.id); confirmingSection = nil
                    }
                } else {
                    if part.isFolder {
                        actionButton(InterfaceLanguage.format("Icône de %@", name), icon: "photo.on.rectangle.angled", key: "symbol-\(part.id)") {
                            pickingSymbol = pickingSymbol == part.id ? nil : part.id
                        }
                        actionButton(InterfaceLanguage.format("Ranger %@ ailleurs", name), icon: "arrow.turn.down.right", key: "move-\(part.id)") { moveDockFolder(part) }
                    }
                    if !part.isDefault, part.parentID == nil {
                        // One icon that opens as a fan, or its shortcuts side by side in the bar.
                        actionButton(InterfaceLanguage.format(part.folded ? "Afficher les raccourcis de %@ dans le dock" : "Faire de %@ un dossier", name),
                                     icon: part.folded ? "rectangle.split.3x1" : "folder", key: "fold-\(part.id)") {
                            library.setDockFolded(part.id, !part.folded)
                        }
                    }
                    actionButton(InterfaceLanguage.format("Renommer %@", name), icon: "pencil", key: "rename-\(part.id)") {
                        sectionName = part.name; sectionNameInvalid = false; confirmingSection = nil; renamingSection = part.id
                    }
                    .focused($folderAction, equals: part.id)
                    if !part.isDefault {
                        actionButton(InterfaceLanguage.format("Supprimer %@", name), icon: "trash", key: "ask-\(part.id)") { renamingSection = nil; confirmingSection = part.id }
                    }
                }
            }
        }
        .padding(.leading, Desk.pt(26) * CGFloat(depth))
        .accessibilityElement(children: .contain).accessibilityIdentifier("settings-dock-section-\(part.isDefault ? "default" : part.name)")
        .id("folder-row-" + part.id)
        if pickingSymbol == part.id, part.isFolder {
            // The icons a folder may be given, and the pictures of its titles.
            DeskGrid(minimum: Desk.pt(54), spacing: Desk.pt(8)) {
                actionButton("Images de ses titres", icon: "rectangle.stack.fill", tint: part.symbol == nil ? .cyan : nil,
                             key: "symbol-\(part.id)-covers") {
                    library.setDockSymbol(part.id, nil); pickingSymbol = nil; returnKeys(to: "action-symbol-\(part.id)")
                }
                ForEach(DockSection.symbols, id: \.self) { symbol in
                    actionButton(DockSection.symbolTitle(symbol), icon: symbol, tint: part.symbol == symbol ? .cyan : nil,
                                 key: "symbol-\(part.id)-\(symbol)") {
                        library.setDockSymbol(part.id, symbol); pickingSymbol = nil; returnKeys(to: "action-symbol-\(part.id)")
                    }
                }
            }
            .padding(.leading, Desk.pt(50) + Desk.pt(26) * CGFloat(depth))
        }
        ForEach(shown) { shortcut in
            HStack(spacing: Desk.pt(12)) {
                Image(systemName: FluxDockItem(kind: shortcut.kind).symbol).font(Desk.system(13, .medium))
                    .foregroundStyle(FluxDockItem(kind: shortcut.kind).tint).frame(width: Desk.pt(30), height: Desk.pt(30))
                    .background(FluxDockItem(kind: shortcut.kind).tint.opacity(0.16), in: RoundedRectangle(cornerRadius: Desk.pt(9), style: .continuous))
                Text(shortcut.title).font(Desk.font(.callout)).lineLimit(1)
                Spacer(minLength: Desk.pt(8))
                actionButton(InterfaceLanguage.format("Retirer %@ du dock", shortcut.title), icon: "minus.circle", key: "unpin-\(part.id)-\(shortcut.id)") {
                    // From this section only: another one may keep it.
                    _ = library.assignDock(shortcut, to: library.dockShelf.sections(holding: shortcut.id).subtracting([part.id]))
                }
            }
            .padding(.leading, Desk.pt(50) + Desk.pt(26) * CGFloat(depth))
        }
    }

    /// What a section of the dock holds for the source in use.
    private func sectionSummary(_ part: DockSection, shortcuts count: Int, folders inside: Int) -> String {
        let shortcuts = InterfaceLanguage.format(count == 1 ? "%lld raccourci" : "%lld raccourcis", count)
        guard part.isFolder else { return count == 0 ? InterfaceLanguage.text("Vide : elle n’apparaît pas dans le dock.") : shortcuts }
        let folders = inside > 0 ? " · " + InterfaceLanguage.format(inside == 1 ? "%lld dossier" : "%lld dossiers", inside) : ""
        return InterfaceLanguage.text("Dossier") + " · " + shortcuts + folders
    }

    private func renameDockSection(_ part: DockSection) {
        if library.renameDockSection(part.id, name: sectionName) { endRenaming(part) }
        else { sectionNameInvalid = true }
    }
    private func endRenaming(_ part: DockSection) {
        renamingSection = nil; sectionNameInvalid = false
        returnKeys(to: "action-rename-\(part.id)")
    }
    /// The keyboard of a Mac goes back to a key when the row it was on closes.
    private func returnKeys(to id: String) {
        #if os(macOS)
        if keys?.focus != nil { keys?.focus = id }
        #endif
    }

    private func positionTile(_ choice: FluxDockPosition) -> some View {
        let selected = dockPosition == choice
        let alignment: Alignment = switch choice {
        case .bottom: .bottom
        case .top: .top
        case .leading: .leading
        case .trailing: .trailing
        }
        let screen = RoundedRectangle(cornerRadius: Desk.pt(9), style: .continuous)
        let tile = RoundedRectangle(cornerRadius: Desk.pt(16), style: .continuous)
        return Button { dockPosition = choice } label: {
            VStack(spacing: Desk.pt(10)) {
                screen.strokeBorder(.white.opacity(0.45), lineWidth: 1.5)
                    .background(.black.opacity(0.25), in: screen)
                    .frame(width: Desk.pt(96), height: Desk.pt(60))
                    .overlay(alignment: alignment) {
                        Capsule().fill(selected ? Color.cyan : .white.opacity(0.75))
                            .frame(width: choice.isVertical ? 7 : 44, height: choice.isVertical ? 30 : 7)
                            .padding(Desk.pt(6))
                    }
                Text(LocalizedStringKey(choice.title)).font(Desk.font(.callout, selected ? .semibold : .regular))
                    .lineLimit(2, reservesSpace: true).multilineTextAlignment(.center)
            }
            .padding(.horizontal, Desk.pt(14)).padding(.vertical, Desk.pt(12)).frame(maxWidth: .infinity)
            .background(.white.opacity(selected ? 0.14 : 0.05), in: tile)
            .overlay(tile.strokeBorder(Color.cyan.opacity(selected ? 0.85 : 0), lineWidth: 2).allowsHitTesting(false))
            .contentShape(tile)
        }
        .buttonStyle(DeskFocusStyle(radius: Desk.pt(16)))
        .accessibilityLabel(Text(LocalizedStringKey(choice.title))).accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityIdentifier("settings-dock-position-\(choice.rawValue)")
        .deskTarget("position-\(choice.rawValue)") { dockPosition = choice }
    }

    private var scopeCaption: String {
        switch themeScope {
        case .everywhere: "Verre et Sans fond laissent aux fenêtres le verre de l’application."
        case .dock: "Les fenêtres gardent le verre de l’application."
        case .windows: "Le dock garde le verre de l’application ; Verre et Sans fond y laissent aussi les fenêtres."
        }
    }

    private func themeTile(_ choice: FluxDockTheme) -> some View {
        let selected = dockTheme == choice
        let tile = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
        return Button { dockTheme = choice } label: {
            VStack(alignment: .leading, spacing: Desk.pt(9)) {
                HStack(spacing: Desk.pt(6)) {
                    let plated = choice.skinned || choice.packName != nil
                    HStack(spacing: Desk.pt(plated ? 4 : 6)) {
                        ForEach([FluxDockItem.live, .movie, .series], id: \.self) { item in
                            FluxDockSwatch(item: item, theme: choice)
                        }
                    }
                    // A skin or a pack draws its plate as well as its icons.
                    .padding(plated ? Desk.pt(5) : 0)
                    .background {
                        if let pack = choice.packName { DockPackPlate(pack: pack, radius: Desk.pt(10)) }
                        else if choice.skinned { DockSkinPlate(theme: choice, radius: Desk.pt(10)) }
                    }
                    Spacer(minLength: 0)
                    if selected { Image(systemName: "checkmark.circle.fill").foregroundStyle(.cyan) }
                }
                Text(LocalizedStringKey(choice.title)).font(Desk.font(.callout, .semibold)).lineLimit(1).minimumScaleFactor(0.85)
                Text(LocalizedStringKey(choice.subtitle)).font(Desk.font(.caption2)).foregroundStyle(.secondary).lineLimit(2, reservesSpace: true)
            }
            .padding(Desk.pt(12)).frame(maxWidth: .infinity, alignment: .leading)
            .background(.white.opacity(selected ? 0.14 : 0.05), in: tile)
            .overlay(tile.strokeBorder(Color.cyan.opacity(selected ? 0.85 : 0), lineWidth: 2).allowsHitTesting(false))
            .contentShape(tile)
        }
        .buttonStyle(DeskFocusStyle(radius: Desk.pt(14)))
        .accessibilityLabel("Thème \(InterfaceLanguage.text(choice.title))").accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityIdentifier("settings-dock-theme-\(choice.rawValue)")
        .deskTarget("dock-theme-\(choice.rawValue)") { dockTheme = choice }
    }

    // MARK: Graphismes

    private var recommended: FluxQualityPreset { FluxGraphics.device.recommended }
    private var currentPreset: FluxQualityPreset? {
        FluxQualityPreset.matching(glass: glass, motion: motion, backdrops: stage != .off,
                                   livePreview: automaticLivePreview, glint: panelGlint, modest: FluxGraphics.device.modest)
    }
    /// « Automatique » holds while the settings are those of the preset it chose.
    private var automaticShown: Bool { automaticQuality && currentPreset == recommended }
    private func apply(_ preset: FluxQualityPreset) {
        FluxGraphics.apply(preset)
        automaticQuality = false
    }
    private func applyAutomatic() {
        FluxGraphics.apply(recommended)
        automaticQuality = true
    }
    /// A detail changed by hand leaves « Automatique ».
    private func detail<Value>(_ binding: Binding<Value>) -> Binding<Value> {
        Binding(get: { binding.wrappedValue }, set: { binding.wrappedValue = $0; automaticQuality = false })
    }
    private func qualityTile(id: String, symbol: String, title: String, subtitle: String, selected: Bool,
                             badge: String? = nil, action: @escaping () -> Void) -> some View {
        let tile = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
        return Button(action: action) {
            VStack(alignment: .leading, spacing: Desk.pt(8)) {
                HStack(spacing: Desk.pt(6)) {
                    Image(systemName: symbol).font(Desk.system(20, .semibold)).foregroundStyle(.cyan)
                    Spacer(minLength: 0)
                    if let badge {
                        Text(LocalizedStringKey(badge)).font(Desk.system(10, .bold)).tracking(1.1).lineLimit(1)
                            .padding(.horizontal, Desk.pt(7)).padding(.vertical, Desk.pt(3))
                            .foregroundStyle(.cyan).background(Color.cyan.opacity(0.18), in: Capsule())
                    }
                    if selected { Image(systemName: "checkmark.circle.fill").foregroundStyle(.cyan) }
                }
                Text(LocalizedStringKey(title)).font(Desk.font(.headline, .semibold)).lineLimit(1)
                Text(LocalizedStringKey(subtitle)).font(Desk.font(.caption)).foregroundStyle(.secondary)
                    .lineLimit(4, reservesSpace: true).fixedSize(horizontal: false, vertical: true)
            }
            .padding(Desk.pt(14)).frame(maxWidth: .infinity, alignment: .leading)
            .background(.white.opacity(selected ? 0.14 : 0.05), in: tile)
            .overlay(tile.strokeBorder(Color.cyan.opacity(selected ? 0.85 : 0), lineWidth: 2).allowsHitTesting(false))
            .contentShape(tile)
        }
        .buttonStyle(DeskFocusStyle(radius: Desk.pt(14)))
        .accessibilityLabel("Préréglage \(InterfaceLanguage.text(title))").accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityIdentifier("settings-preset-\(id)")
        .deskTarget("preset-\(id)", perform: action)
    }

    /// "dans option choix qualité graphique comme dans un jeu" (David, 26/11).
    private var graphicsSettings: some View {
        VStack(alignment: .leading, spacing: Desk.pt(16)) {
            section("Qualité graphique", "Comme dans un jeu : un préréglage règle d’un coup le verre, les mouvements, le repère du panneau actif, les fonds et l’aperçu des chaînes. Automatique suit l’appareil.") {
                Label("Appareil détecté : \(InterfaceLanguage.text(FluxGraphics.device.title)). Conseillé : \(InterfaceLanguage.text(recommended.title)).",
                      systemImage: Self.deviceSymbol)
                    .font(Desk.font(.callout, .medium)).foregroundStyle(.white.opacity(0.86))
                    .fixedSize(horizontal: false, vertical: true)
                HStack(alignment: .top, spacing: Desk.pt(12)) {
                    qualityTile(id: "automatic", symbol: "wand.and.stars", title: "Automatique",
                                subtitle: InterfaceLanguage.format("Suit l’appareil : %@ sur celui-ci.", InterfaceLanguage.text(recommended.title)),
                                selected: automaticShown, action: applyAutomatic)
                    ForEach(FluxQualityPreset.allCases) { preset in
                        qualityTile(id: preset.rawValue, symbol: preset.symbol, title: preset.title,
                                    subtitle: preset.subtitle(modest: FluxGraphics.device.modest),
                                    selected: !automaticShown && currentPreset == preset,
                                    badge: preset == recommended ? "CONSEILLÉ" : nil) { apply(preset) }
                    }
                }
                if !automaticShown && currentPreset == nil {
                    Text("Personnalisé : les réglages plus bas ne suivent aucun préréglage.")
                        .font(Desk.font(.caption)).foregroundStyle(.secondary)
                }
            }
            #if os(tvOS)
            // "faudrait pouvoir choisir dans option les marges ou carrement
            // la mire par exemple comme dans les jeux" (David, 2/12).
            section("Marges de l’écran", "Si l’image dépasse des bords du téléviseur, réglez-les avec la mire.") {
                HStack(spacing: Desk.pt(12)) {
                    settingsKey("Régler avec la mire", symbol: "viewfinder", prominent: true) { calibratingScreen = true }
                    if !DeskMargins.shared.value.isStandard {
                        settingsKey("Valeurs d’origine", symbol: "arrow.uturn.backward") { DeskMargins.shared.save(.standard) }
                    }
                }
                let margins = DeskMargins.shared.value
                Text("Haut \(Int(margins.top)) · Bas \(Int(margins.bottom)) · Gauche \(Int(margins.leading)) · Droite \(Int(margins.trailing))")
                    .font(Desk.font(.caption).monospacedDigit()).foregroundStyle(.secondary)
                    .accessibilityIdentifier("settings-screen-margins")
            }
            #endif
            section("Réglages détaillés", "Chacun se change à part ; en changer un quitte Automatique.") {
                DeskToggle(title: "Liquid Glass", isOn: detail($glass))
                #if os(tvOS)
                Text(FluxAppearance.systemGlass
                     ? "Le verre d’Apple sur les panneaux, comme sur un Mac, et le flou derrière une fiche. Coupé : des surfaces sombres, plus légères à afficher."
                     : "Des panneaux de verre comme sur un Mac. tvOS réserve son propre verre aux Apple TV 4K de 2ᵉ génération et suivantes : sur celle-ci, il est dessiné avec le flou du système. Coupé : des surfaces sombres, plus légères à afficher.")
                    .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                DeskToggle(title: "Mouvements de la sélection", isOn: detail($motion))
                Text(FluxAppearance.systemGlass
                     ? "Ce qui est sélectionné grandit et suit le pouce posé sur la télécommande ; les icônes du dock glissent. Coupés : la sélection s’affiche d’un coup."
                     : "Ce qui est sélectionné grandit, et les icônes du dock glissent. Coupés si ces mouvements saccadent sur cette Apple TV : la sélection s’affiche alors d’un coup.")
                    .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                #else
                Text(FluxAppearance.nativeAvailable ? "Effet Apple natif disponible." : "Matériau translucide système sur cette version d’OS.")
                    .font(Desk.font(.caption)).foregroundStyle(.secondary)
                #endif
                DeskChoice(title: "Repère du panneau actif", options: FluxPanelGlint.allCases.map { ($0, $0.title) },
                           selection: detail($panelGlint))
                Text(LocalizedStringKey(Self.glintCaption)).font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                DeskToggle(title: "Afficher les fonds", isOn: detail(Binding(get: { stage != .off }, set: { stage = $0 ? .orbit : .off })))
                Text("Les images dessinées derrière les écrans, choisies dans le studio. Elles disparaissent pendant la lecture plein écran.")
                    .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            section("Aperçu des chaînes TV", "La chaîne sélectionnée s’anime dans son écran après un délai.") {
                DeskToggle(title: "Aperçu TV automatique", isOn: detail($automaticLivePreview))
                DeskChoice(title: "Délai avant l’aperçu TV", options: LiveTVPreviewDelay.allCases.map { ($0, $0.title) },
                           selection: $livePreviewDelay).disabled(!automaticLivePreview)
                Text("Un seul aperçu à la fois, muet au départ. Le bouton Son active son audio ; Regarder ouvre la chaîne. Changer de chaîne, de catégorie ou d’espace arrête l’aperçu précédent.")
                    .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                settingsKey("Graphismes par défaut", symbol: "arrow.uturn.backward") {
                    applyAutomatic(); livePreviewDelay = LiveTVPreviewDelay.platformDefault
                }
            }
        }
    }

    // MARK: Télécommande et clavier

    private var remoteSettings: some View {
        VStack(alignment: .leading, spacing: Desk.pt(16)) {
            RemoteKeySettings()
            #if os(tvOS)
            // "faut pouvoir choisir mode classique ou mode souris, soit dans
            // option soit un système facile pour basculer, voire les deux" (David, 26/11).
            section("Mode de la télécommande", "Classique : un glissement sur le pavé tactile va d’un élément au suivant. Souris : un pointeur suit le pouce, et un clic appuie sur ce qu’il survole.") {
                HStack(alignment: .top, spacing: Desk.pt(12)) {
                    ForEach(FluxRemoteMode.allCases) { mode in remoteModeTile(mode) }
                }
                DeskToggle(title: "Maintenir Lecture/Pause pour changer de mode", isOn: $remoteToggles)
                    .accessibilityIdentifier("remote-play-hold")
                RemoteHoldHint(enabled: remoteToggles)
            }
            // "zapper en glissant c danger aussi je trouve, faut un glissage
            // plus long un mouvement plus engagé" (David, 14/12/2026).
            section("Changer de chaîne", "Sur l’image d’une chaîne, un appui en haut ou en bas de l’anneau change toujours de chaîne. Un glissement du pouce le fait selon votre choix.") {
                DeskChoice(title: "En glissant", options: ZapSlide.allCases.map { ($0, $0.title) }, selection: $zapSlide)
                Text(LocalizedStringKey(Self.zapSlideCaption(zapSlide))).font(Desk.font(.caption)).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            // "plus de choix de pointeurs, de taille et de vitesse" (David, 27/11).
            section("Pointeur", "Son allure en mode souris. Un appui sur un bord du pavé déplace toujours la sélection, comme une flèche.") {
                Text("Forme").font(Desk.font(.callout, .semibold)).foregroundStyle(.white.opacity(0.78))
                DeskFlow(spacing: Desk.pt(10)) {
                    ForEach(FluxPointerShape.allCases) { shape in pointerShapeTile(shape) }
                }
                Text("Couleur").font(Desk.font(.callout, .semibold)).foregroundStyle(.white.opacity(0.78))
                DeskFlow(spacing: Desk.pt(10)) {
                    ForEach(FluxPointerColor.allCases) { color in pointerColorSwatch(color) }
                }
                DeskChoice(title: "Taille", options: FluxPointerSize.allCases.map { ($0, $0.title) }, selection: $pointerSize)
                DeskChoice(title: "Vitesse", options: FluxPointerSpeed.allCases.map { ($0, $0.title) }, selection: $pointerSpeed)
                DeskChoice(title: "Accélération", options: FluxPointerAcceleration.allCases.map { ($0, $0.title) },
                           selection: $pointerAcceleration)
                Text(LocalizedStringKey(Self.accelerationCaption(pointerAcceleration))).font(Desk.font(.caption)).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                pointerPreview
            }
            #endif
            section("Touche Retour", "Ce que fait Retour dans un écran de films, de séries ou de chaînes.") {
                DeskChoice(title: "Retour dans un écran", options: DeskBackBehavior.offered.map { ($0, $0.title) },
                           selection: $backBehavior)
                Text(LocalizedStringKey(backCaption(backBehavior))).font(Desk.font(.caption)).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                settingsKey(Self.resetKeysTitle, symbol: "arrow.uturn.backward") {
                    backBehavior = .defaultValue
                    #if os(tvOS)
                    remoteMode = .defaultValue; remoteToggles = FluxRemoteMode.toggleDefault; zapSlide = .defaultValue
                    pointerSpeed = .defaultValue; pointerSize = .defaultValue; pointerShape = .defaultValue
                    pointerAcceleration = .defaultValue; pointerColor = .defaultValue
                    #endif
                }
            }
        }
    }

    private func backCaption(_ behavior: DeskBackBehavior) -> String {
        switch behavior {
        case .bar: "Depuis une grille ou une liste, Retour mène d’abord au bouton Retour de la barre du haut, d’où l’accueil et le dock sont à portée. Un second Retour quitte l’écran."
        case .leave: "Retour revient tout de suite à l’écran précédent, comme avant la 0.9.4."
        case .plan: "Retour encadre le haut, la colonne, le contenu, l’aperçu et le dock, et montre où mène chaque flèche : une flèche entre dans la partie voisine, OK referme, un second Retour quitte l’écran."
        }
    }

    #if os(tvOS)
    private static func zapSlideCaption(_ slide: ZapSlide) -> String {
        switch slide {
        case .off: "Un pouce qui glisse ne change jamais de chaîne : il montre seulement le bandeau de la chaîne."
        case .long: "Le pouce traverse la moitié du pavé, bien droit vers le haut ou le bas, d’un seul geste : une chaîne par glissement. Plus court, il montre seulement le bandeau de la chaîne."
        case .short: "Le moindre glissement du pouce change de chaîne."
        }
    }
    private func remoteModeTile(_ mode: FluxRemoteMode) -> some View {
        let selected = remoteMode == mode
        let tile = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
        return Button { remoteMode = mode } label: {
            HStack(alignment: .top, spacing: Desk.pt(14)) {
                Image(systemName: mode.symbol).font(Desk.system(26, .semibold)).foregroundStyle(.cyan)
                    .frame(width: Desk.pt(40))
                VStack(alignment: .leading, spacing: Desk.pt(4)) {
                    Text(LocalizedStringKey(mode.title)).font(Desk.font(.headline, .semibold))
                    Text(LocalizedStringKey(mode.subtitle)).font(Desk.font(.caption)).foregroundStyle(.secondary)
                        .lineLimit(3, reservesSpace: true).fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 0)
                if selected { Image(systemName: "checkmark.circle.fill").foregroundStyle(.cyan) }
            }
            .padding(Desk.pt(14)).frame(maxWidth: .infinity, alignment: .leading)
            .background(.white.opacity(selected ? 0.14 : 0.05), in: tile)
            .overlay(tile.strokeBorder(Color.cyan.opacity(selected ? 0.85 : 0), lineWidth: 2).allowsHitTesting(false))
            .contentShape(tile)
        }
        .buttonStyle(DeskFocusStyle(radius: Desk.pt(14)))
        .accessibilityLabel("Mode \(InterfaceLanguage.text(mode.title).lowercased())").accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityIdentifier("settings-remote-mode-\(mode.rawValue)")
        // Without its place the pointer could not press it: from « Souris »,
        // « Classique » could not be chosen (David, 27/11).
        .deskTarget("remote-mode-\(mode.rawValue)") { remoteMode = mode }
    }

    private func pointerShapeTile(_ shape: FluxPointerShape) -> some View {
        let selected = pointerShape == shape
        let tile = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
        return Button { pointerShape = shape } label: {
            VStack(spacing: Desk.pt(8)) {
                FluxPointerGlyph(shape: shape, color: pointerColor, height: Desk.tv(40))
                    .frame(width: Desk.pt(70), height: Desk.pt(64))
                Text(LocalizedStringKey(shape.title)).font(Desk.font(.callout, selected ? .semibold : .regular)).lineLimit(1)
            }
            .padding(.horizontal, Desk.pt(14)).padding(.vertical, Desk.pt(12))
            .frame(minWidth: Desk.pt(112))
            .background(.white.opacity(selected ? 0.14 : 0.05), in: tile)
            .overlay(tile.strokeBorder(Color.cyan.opacity(selected ? 0.85 : 0), lineWidth: 2).allowsHitTesting(false))
            .contentShape(tile)
        }
        .buttonStyle(DeskFocusStyle(radius: Desk.pt(14)))
        .accessibilityLabel("Pointeur \(InterfaceLanguage.text(shape.title).lowercased())").accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityIdentifier("settings-pointer-shape-\(shape.rawValue)")
        .deskTarget("pointer-shape-\(shape.rawValue)") { pointerShape = shape }
    }

    private func pointerColorSwatch(_ color: FluxPointerColor) -> some View {
        let selected = pointerColor == color
        let tile = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
        return Button { pointerColor = color } label: {
            VStack(spacing: Desk.pt(6)) {
                Circle().fill(Color(uiColor: UIColor(pointer: color)))
                    .overlay(Circle().strokeBorder(Color(uiColor: UIColor(pointerEdge: color)), lineWidth: 2))
                    .frame(width: Desk.pt(36), height: Desk.pt(36))
                    .padding(Desk.pt(4))
                    .overlay(Circle().strokeBorder(Color.cyan.opacity(selected ? 0.95 : 0), lineWidth: 3))
                Text(LocalizedStringKey(color.title)).font(Desk.font(.caption, selected ? .semibold : .regular)).lineLimit(1)
            }
            .padding(.horizontal, Desk.pt(12)).padding(.vertical, Desk.pt(8))
            .frame(minWidth: Desk.pt(84))
            .background(.white.opacity(selected ? 0.12 : 0.04), in: tile)
            .contentShape(tile)
        }
        .buttonStyle(DeskFocusStyle(radius: Desk.pt(14)))
        .accessibilityLabel("Couleur \(InterfaceLanguage.text(color.title).lowercased())").accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityIdentifier("settings-pointer-color-\(color.rawValue)")
        .deskTarget("pointer-color-\(color.rawValue)") { pointerColor = color }
    }

    /// The pointer at its size on the screen, and as it rides a list.
    private var pointerPreview: some View {
        let panel = RoundedRectangle(cornerRadius: Desk.pt(16), style: .continuous)
        return HStack(alignment: .center, spacing: Desk.pt(28)) {
            VStack(spacing: Desk.pt(8)) {
                FluxPointerGlyph(shape: pointerShape, color: pointerColor, height: Desk.tv(CGFloat(pointerSize.height)))
                    .frame(minWidth: Desk.pt(60), minHeight: Desk.pt(60))
                Text("Pointeur").font(Desk.font(.caption, .semibold)).foregroundStyle(.secondary)
            }
            VStack(spacing: Desk.pt(8)) {
                FluxPointerGlyph(shape: pointerShape, color: pointerColor, height: Desk.tv(CGFloat(pointerSize.height)), riding: true)
                    .frame(minWidth: Desk.pt(60), minHeight: Desk.pt(60))
                Text("Sur une liste").font(Desk.font(.caption, .semibold)).foregroundStyle(.secondary)
            }
            Text("Sur une liste, le pointeur devient une flèche de défilement qui reste à sa hauteur : vers le haut ou le bas, le pouce fait défiler la liste sous lui, et ce qu’il désigne est sélectionné. Vers la gauche ou la droite, il longe la ligne ; tiré au-delà d’un bord, il sort de la liste. Un coup de pouce lance la liste, un toucher l’arrête.")
                .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(Desk.pt(16)).frame(maxWidth: .infinity, alignment: .leading)
        .background(.white.opacity(0.05), in: panel)
        .accessibilityElement(children: .combine)
    }

    private static func accelerationCaption(_ acceleration: FluxPointerAcceleration) -> String {
        switch acceleration {
        case .none: "Le pointeur va aussi loin que le pouce, lent ou rapide."
        case .gentle: "Comme un trackpad : plus fin quand le pouce va lentement, jusqu’à deux fois plus loin d’un geste vif."
        case .strong: "Plus fin encore au ralenti, jusqu’à trois fois plus loin d’un geste vif : un coup de pouce traverse l’écran."
        }
    }
    #endif

    // MARK: Apparence

    #if os(macOS) || os(tvOS)
    private func showStudio(_ shelf: StudioShelf) {
        #if os(tvOS)
        studio = shelf
        #else
        openStudio?(shelf)
        #endif
    }

    private func studioAction(_ shelf: StudioShelf) -> some View {
        Button { showStudio(shelf) } label: {
            Label("Essayer en plein écran", systemImage: "arrow.up.left.and.arrow.down.right")
        }
        .deskKey(prominent: true)
        .accessibilityLabel(Text("Essayer en plein écran") + Text(verbatim: " · ") + Text(LocalizedStringKey(shelf.title)))
        .accessibilityIdentifier("settings-studio-\(shelf.rawValue)")
        .deskTarget("studio-\(shelf.rawValue)") { showStudio(shelf) }
    }
    #endif

    /// Unified Apparence menu: every setting appears once, in a clear order,
    /// with no duplicate Studio section and no truncated system Picker.
    private var appearanceSettings: some View {
        VStack(alignment: .leading, spacing: Desk.pt(16)) {
            languageSection
            selectionColorSection
            if inline && !overPlayback { themeSection }
            #if os(macOS) || os(tvOS)
            backdropsSection
            #endif
            // « sert a quoi ça on a plus de fond uni » (David, 10/12) : said as what it changes
            // today — the colour of the markers of a screen, and that of its background only
            // where the studio leaves it without a picture.
            section("Couleurs des écrans", "La couleur des repères de chaque écran (titres, barres, touches) et celle de son fond quand il n’a pas d’image.") {
                environmentColours(.cinema, selection: $cinemaTheme)
                environmentColours(.videoClub, selection: $seriesTheme)
                environmentColours(.livingRoom, selection: $tvTheme)
            }
            #if os(macOS) || os(tvOS)
            titlePictureSection
            #endif
            section("Fiches et jaquettes", "La fiche des films et séries présente la description, la boîte du titre, la lecture et les favoris.") {
                DeskToggle(title: "Afficher les jaquettes", isOn: $artwork)
                DeskToggle(title: "Chercher les bandes-annonces en ligne", isOn: $onlineTrailers)
                Text("Les bandes-annonces sont cherchées dans la langue de l’application, sinon dans celle du film. Le nom et l’année du film sont envoyés à Wikidata et à Internet Archive, l’identifiant d’une vidéo à YouTube, et le numéro du film à The Movie Database quand sa clé est enregistrée ci-dessous. Le film lui-même n’est jamais lu à leur place.")
                    .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                tmdbKeyRow
                CatalogLookChoices()
            }
            #if !os(tvOS)
            section("Télécommande à l’écran", "La télécommande dessinée sur le catalogue, et son allure.") {
                if let remoteVisible { DeskToggle(title: "Afficher la télécommande virtuelle", isOn: remoteVisible) }
                DeskChoice(title: "Télécommande virtuelle", options: [(RemoteAppearance.black, "Noire tactile"), (RemoteAppearance.silver, "Aluminium")],
                           selection: $remoteAppearance)
            }
            #endif
            section("Apparence par défaut", "Réinitialiser l’apparence de tous les écrans.") {
                Button {
                    artwork = true; onlineTrailers = true; resetCatalogLook()
                    cinemaTheme = .neo90; seriesTheme = .neo90; tvTheme = .neo90
                    selectionShade = SelectionShade.defaultValue
                    selectionColor = .defaultValue
                    storedBackdrops = ""
                    if inline && !overPlayback { dockTheme = .defaultValue; spaceThemes = ""; themeScope = .defaultValue }
                } label: {
                    Label("Apparence par défaut", systemImage: "arrow.uturn.backward")
                }
                .deskKey()
                .accessibilityIdentifier("settings-appearance-reset")
                .deskTarget("appearance-reset") {
                    artwork = true; onlineTrailers = true; resetCatalogLook()
                    cinemaTheme = .neo90; seriesTheme = .neo90; tvTheme = .neo90
                    selectionShade = SelectionShade.defaultValue
                    selectionColor = .defaultValue
                    storedBackdrops = ""
                    if inline && !overPlayback { dockTheme = .defaultValue; spaceThemes = ""; themeScope = .defaultValue }
                }
            }
        }
    }

    private func resetCatalogLook() {
        for key in [FluxAppearance.densityKey, CatalogLook.storageKey, CatalogSpacing.storageKey, CatalogSleeveNames.storageKey] {
            UserDefaults.standard.removeObject(forKey: key)
        }
    }

    /// Full native language pills in the app's own style — the two interface
    /// languages (David, 10/12 : « on va rester sur français anglais »), never
    /// truncated on Apple TV or Mac, with `FluxSelection` frame and no system
    /// Picker/Menu.
    private var languageSection: some View {
        let choices: [(code: String, label: String, native: Bool)] =
            [("system", InterfaceLanguage.text("Langue de l’appareil"), false)]
            + InterfaceLanguage.options.map { ($0.0, $0.1, true) }
        return section("Langue", "La langue des menus et des messages.") {
            DeskFlow(spacing: Desk.pt(6)) {
                ForEach(choices, id: \.code) { choice in
                    let selected = interfaceLanguage == choice.code
                    Button { chooseLanguage(choice.code) } label: {
                        HStack(spacing: Desk.pt(5)) {
                            Text(verbatim: choice.label)
                                .font(Desk.font(.caption, selected ? .semibold : .medium))
                                .lineLimit(1)
                                .fixedSize()
                            if selected {
                                Image(systemName: "checkmark")
                                    .font(Desk.font(.caption2, .bold))
                                    .accessibilityHidden(true)
                            }
                        }
                        .foregroundStyle(.white)
                        .padding(.horizontal, Desk.pt(11)).padding(.vertical, Desk.pt(6))
                        .frame(minWidth: Desk.pt(56))
                        .background(selected ? Color.cyan.opacity(0.34) : Color.white.opacity(0.08), in: Capsule())
                        .overlay(Capsule().strokeBorder(selected ? Color.cyan.opacity(0.85) : Color.white.opacity(0.14), lineWidth: 1).allowsHitTesting(false))
                        .contentShape(Capsule())
                    }
                    .buttonStyle(DeskFocusStyle(radius: Desk.pt(18), stationary: true))
                    .accessibilityLabel("\(InterfaceLanguage.text("Langue")) : \(choice.label)")
                    .accessibilityValue(selected ? "Sélectionné" : "")
                    .accessibilityAddTraits(selected ? .isSelected : [])
                    .accessibilityIdentifier("settings-interface-language-\(choice.code)")
                    .deskTarget("interface-language-\(choice.code)") { chooseLanguage(choice.code) }
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("settings-interface-language")
        }
    }

    #if os(macOS) || os(tvOS)
    private var backdropSummaryLine: String {
        let choices = FluxBackdropChoices.reading(storedBackdrops)
        let base: String
        switch choices.all.mode {
        case .automatic: base = InterfaceLanguage.text("Automatique")
        case .plain: base = InterfaceLanguage.text("Fond uni")
        case .pictures:
            let count = choices.all.shown.count
            if count > 1 { base = "\(InterfaceLanguage.text("Diaporama")) (\(count))" }
            else { base = InterfaceLanguage.text("Image fixe") }
        }
        let ownCount = choices.own.count
        if ownCount > 0 {
            return "\(base) · \(InterfaceLanguage.text("Écran par écran")) (\(ownCount))"
        }
        return "\(base) · \(InterfaceLanguage.text("Tous les écrans"))"
    }

    private var backdropsSection: some View {
        section("Fonds d’écran", "Les images derrière chaque écran, seules ou en diaporama.") {
            HStack(spacing: Desk.pt(12)) {
                Text(verbatim: backdropSummaryLine)
                    .font(Desk.font(.callout, .medium))
                    .foregroundStyle(.white.opacity(0.9))
                    .lineLimit(2)
                    .frame(maxWidth: .infinity, alignment: .leading)
                studioAction(.backdrops)
            }
        }
    }
    #endif

    /// "les elements selectionné on va faire le faire en rouge en fait, ou
    /// choix de la couleur du cadre des elements selectionné dans le menu
    /// options" (David, 3/12).
    private var selectionColorSection: some View {
        section("Couleur de la sélection", "Le cadre de la chaîne, de la jaquette ou du bouton sélectionnés, sur tous les écrans.") {
            DeskFlow(spacing: Desk.pt(8)) {
                ForEach(SelectionColor.allCases) { color in selectionColorSwatch(color) }
            }
        }
    }

    private func selectionColorSwatch(_ color: SelectionColor) -> some View {
        let selected = selectionColor == color
        let tile = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
        let sample = RoundedRectangle(cornerRadius: Desk.pt(7), style: .continuous)
        return Button { selectionColor = color } label: {
            VStack(spacing: Desk.pt(6)) {
                // A tile as it is when it is selected, in this colour.
                sample.fill(.black.opacity(0.55))
                    .overlay(sample.strokeBorder(.selectionFrame, lineWidth: Desk.pt(4)))
                    .frame(width: Desk.pt(62), height: Desk.pt(36))
                    .environment(\.fluxSelectionColor, color)
                HStack(spacing: Desk.pt(5)) {
                    Text(LocalizedStringKey(color.title)).font(Desk.font(.caption, selected ? .semibold : .regular)).lineLimit(1).fixedSize()
                    if selected { Image(systemName: "checkmark").font(Desk.font(.caption2, .bold)) }
                }
            }
            .padding(.horizontal, Desk.pt(12)).padding(.vertical, Desk.pt(9))
            .frame(minWidth: Desk.pt(92))
            .background(.white.opacity(selected ? 0.14 : 0.05), in: tile)
            .contentShape(tile)
        }
        .buttonStyle(DeskFocusStyle(radius: Desk.pt(14), stationary: true))
        .accessibilityLabel(Text("Couleur de la sélection") + Text(verbatim: " : ") + Text(LocalizedStringKey(color.title)))
        .accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityIdentifier("settings-selection-color-\(color.rawValue)")
        .deskTarget("selection-color-\(color.rawValue)") { selectionColor = color }
    }

    /// The theme of the dock and the windows, on every screen or screen by screen.
    private var themeSection: some View {
        let own = FluxDockThemeChoices.parse(spaceThemes)
        return section("Thème", "L’apparence du dock et des fenêtres, sur tous les écrans ou écran par écran.") {
            HStack(spacing: Desk.pt(10)) {
                #if os(macOS) || os(tvOS)
                studioAction(.dock)
                #endif
                if !own.isEmpty { settingsKey("Le même thème sur tous les écrans", symbol: "rectangle.on.rectangle") { spaceThemes = "" } }
            }
            if !own.isEmpty {
                Text(InterfaceLanguage.text("Gardent leur propre thème :") + " "
                     + FluxSpace.allCases.compactMap { space in
                         own[space].map { "\(InterfaceLanguage.text(space.title)) (\(InterfaceLanguage.text($0.title)))" }
                     }.joined(separator: ", ") + ".")
                    .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            // "theme general et on choisit que doc ou le reste" (David, 28/11).
            DeskChoice(title: "Le thème habille", options: FluxThemeScope.allCases.map { ($0, $0.title) }, selection: $themeScope)
            Text(LocalizedStringKey(scopeCaption)).font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            ForEach(FluxDockTheme.Family.allCases) { family in
                Text(LocalizedStringKey(family.title)).font(Desk.font(.headline, .semibold)).foregroundStyle(.secondary)
                // Built at once: the keys reach a theme below the edge of the page.
                DeskGrid(minimum: Desk.pt(170), spacing: Desk.pt(10)) {
                    ForEach(family.themes) { choice in themeTile(choice) }
                }
            }
        }
    }

    #if os(macOS) || os(tvOS)
    /// The picture of the film or series selected, behind the screen: "les
    /// images de fond sont trop assombries, on doit pouvoir le régler", then
    /// "tu fais dans le menu option le moyen de régler cette option" (David,
    /// 28/11). It shows only with the artwork.
    private var titlePictureSection: some View {
        section("Image du titre", "Derrière le film ou la série sélectionnés, leur image remplit l’écran. Elle est assombrie là où se lisent la fiche, le haut de l’écran et les titres, davantage sur une image claire.") {
            DeskChoice(title: "Assombrissement", options: SelectionShade.allCases.map { ($0, $0.title) }, selection: $selectionShade)
                .disabled(!artwork)
            Text(LocalizedStringKey(artwork ? shadeCaption(selectionShade) : "Les jaquettes sont masquées (Fiches et jaquettes) : les écrans gardent leur fond."))
                .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
    }

    private func shadeCaption(_ shade: SelectionShade) -> String {
        switch shade {
        case .none: "Dans le catalogue, chaque lettre devient noire ou blanche selon la couleur du fond."
        case .light: "Un voile léger sous le texte, plus dense sur une image claire."
        case .medium: "Un voile plus dense renforce le contraste sous le texte."
        case .strong: "Le plus sombre, comme jusqu’à la 0.9.15."
        }
    }
    #endif

    /// The colours of one screen: its name, then its themes.
    @ViewBuilder private func environmentColours(_ environment: MediaEnvironment, selection: Binding<VideoClubTheme>) -> some View {
        Text(InterfaceLanguage.text(environment.kind.frenchTitle)).font(Desk.font(.headline, .semibold)).foregroundStyle(.secondary)
        DeskGrid(minimum: Desk.pt(160), spacing: Desk.pt(10)) {
            ForEach(VideoClubTheme.allCases, id: \.self) { candidate in themeButton(candidate, selection: selection, place: environment.title) }
        }
    }

    private func themeButton(_ candidate: VideoClubTheme, selection: Binding<VideoClubTheme>, place: String) -> some View {
        let palette = candidate.palette
        let selected = selection.wrappedValue == candidate
        return Button { selection.wrappedValue = candidate } label: {
            VStack(alignment: .leading, spacing: Desk.pt(9)) {
                HStack(spacing: Desk.pt(5)) {
                    ForEach([palette.wall, palette.wood, palette.accent, palette.second].indices, id: \.self) { i in
                        let p = [palette.wall, palette.wood, palette.accent, palette.second][i]
                        Circle().fill(Color(red: p.x, green: p.y, blue: p.z)).frame(width: Desk.pt(16), height: Desk.pt(16))
                    }
                    Spacer(minLength: 0)
                    if selected { Image(systemName: "checkmark.circle.fill").foregroundStyle(.white) }
                }
                Text(LocalizedStringKey(candidate.title)).font(Desk.font(.callout, .semibold)).lineLimit(1).minimumScaleFactor(0.85)
                Text(LocalizedStringKey(candidate.subtitle)).font(Desk.font(.caption2)).foregroundStyle(.secondary).lineLimit(2)
            }.padding(Desk.pt(12)).frame(maxWidth: .infinity, alignment: .leading)
                .background(.white.opacity(selected ? 0.15 : 0.05), in: RoundedRectangle(cornerRadius: Desk.pt(14)))
                .overlay(RoundedRectangle(cornerRadius: Desk.pt(14)).strokeBorder(Color(red: palette.accent.x, green: palette.accent.y, blue: palette.accent.z).opacity(selected ? 0.95 : 0.15), lineWidth: selected ? 2 : 1))
        }.buttonStyle(DeskFocusStyle(radius: Desk.pt(14)))
        .accessibilityLabel(selected ? InterfaceLanguage.format("%@, sélectionné", InterfaceLanguage.text(candidate.title)) : InterfaceLanguage.text(candidate.title))
        .accessibilityAddTraits(selected ? .isSelected : [])
        .deskTarget("theme-\(place)-\(candidate.rawValue)") { selection.wrappedValue = candidate }
    }

    private func licenceRow(_ name: String, _ detail: String, _ source: String) -> some View {
        VStack(alignment: .leading, spacing: Desk.pt(3)) {
            HStack(spacing: Desk.pt(10)) {
                Text(LocalizedStringKey(name)).font(Desk.font(.body, .semibold))
                Text(LocalizedStringKey(detail)).font(Desk.font(.callout)).foregroundStyle(.secondary)
            }
            #if os(tvOS)
            Text(verbatim: source).font(Desk.font(.caption).monospaced()).foregroundStyle(.white.opacity(0.7))
            #else
            if let url = URL(string: "https://" + source) {
                Link(destination: url) { Text(verbatim: source) }.font(Desk.font(.caption))
            }
            #endif
        }
        .accessibilityElement(children: .contain)
        #if os(tvOS)
        // A licence line takes the remote, as every line of the page does
        // (David, 10/12 : « ses lignes de texte ne prennent pas la sélection »).
        .fluxReachableLine()
        #endif
    }

    private func choice(_ title: String, value: Binding<Int>, values: [Int], unit: String) -> some View {
        let choices = Array(Set(values + [value.wrappedValue])).sorted()
        // The units are words of the catalogue too: "%lld s", "%lld ms", "%lld Mbit/s".
        return DeskChoice(title: title,
                          options: choices.map { ($0, $0 == 0 && unit == "Mbit/s" ? "Automatique" : unit.isEmpty ? "\($0)" : InterfaceLanguage.format("%lld " + unit, $0)) },
                          selection: value)
    }

    /// Tracks of the media on screen; `off` adds the row that shows none.
    private func trackList(_ title: String, tracks: [PlaybackTrack], off: Bool, empty: String,
                           select: @escaping (String?) -> Void) -> some View {
        VStack(alignment: .leading, spacing: Desk.pt(6)) {
            Text(LocalizedStringKey(title)).font(Desk.font(.callout, .semibold)).foregroundStyle(.white.opacity(0.78))
            if tracks.isEmpty {
                reachable(Text(LocalizedStringKey(empty)).font(Desk.font(.body)).foregroundStyle(.secondary))
            } else {
                if off { trackRow("Désactivés", list: title, selected: !tracks.contains(where: \.selected)) { select(nil) } }
                ForEach(tracks) { track in trackRow(track.title, list: title, selected: track.selected) { select(track.id) } }
            }
        }
    }

    private func trackRow(_ title: String, list: String, selected: Bool, action: @escaping () -> Void) -> some View {
        let shape = RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous)
        return Button(action: action) {
            HStack(spacing: Desk.pt(10)) {
                Image(systemName: selected ? "checkmark.circle.fill" : "circle")
                    .font(Desk.font(.body)).foregroundStyle(selected ? Color.cyan : Color.white.opacity(0.5))
                Text(LocalizedStringKey(title)).font(Desk.font(.body, selected ? .semibold : .regular)).lineLimit(1).minimumScaleFactor(0.85)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, Desk.pt(12)).padding(.vertical, Desk.pt(9))
            .frame(maxWidth: Desk.pt(520), alignment: .leading)
            .background(.white.opacity(selected ? 0.14 : 0.06), in: shape)
            .contentShape(shape)
        }
        .buttonStyle(DeskFocusStyle(radius: Desk.pt(12)))
        .accessibilityLabel(LocalizedStringKey(title)).accessibilityValue(selected ? "Sélectionnée" : "")
        .deskTarget("track-\(list)-\(title)", perform: action)
    }
}

/// A translucent card inside the settings panel, which is already glass.
private struct SettingsCard: ViewModifier {
    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: Desk.pt(20), style: .continuous)
        let fill = 0.33, border = 0.13
        content
            .background(.black.opacity(fill), in: shape)
            .overlay(shape.strokeBorder(.white.opacity(border), lineWidth: 1).allowsHitTesting(false))
    }
}

/// One destination drawn the way a dock theme draws it, for the theme tiles.
private struct FluxDockSwatch: View {
    let item: FluxDockItem
    let theme: FluxDockTheme
    var body: some View {
        let tint = item.tint
        let shape = RoundedRectangle(cornerRadius: Desk.pt(8), style: .continuous)
        let glyph = Image(systemName: item.symbol).font(Desk.system(13, .medium)).frame(width: Desk.pt(28), height: Desk.pt(28))
        switch theme {
        case .vivid:
            glyph.foregroundStyle(.white)
                .background(LinearGradient(colors: [tint, tint.opacity(0.6)], startPoint: .top, endPoint: .bottom), in: shape)
        case .neon:
            glyph.foregroundStyle(tint).shadow(color: tint.opacity(0.8), radius: Desk.pt(4))
                .background(Color(red: 0.02, green: 0.025, blue: 0.06), in: shape)
                .overlay(shape.strokeBorder(tint.opacity(0.6), lineWidth: 1))
        case .floating:
            glyph.foregroundStyle(.white.opacity(0.92)).background(.white.opacity(0.10), in: Circle())
        case .glass, .smoked:
            // The same tinted tile on a clear or a dark plate.
            glyph.foregroundStyle(.white)
                .background(LinearGradient(colors: [tint.opacity(0.52), tint.opacity(0.18)], startPoint: .top, endPoint: .bottom), in: shape)
                .background(theme == .smoked ? Color(red: 0.035, green: 0.04, blue: 0.055) : Color.white.opacity(0.10), in: shape)
                .overlay(shape.strokeBorder(.white.opacity(0.30), lineWidth: 1))
        default:
            // A skin draws its own tile, as its dock does; pixels keep their
            // square on a side of 32.
            let side = Desk.pt(theme.pixelated ? 32 : 28)
            Group {
                if let pack = theme.packName {
                    DockPackDestination(theme: theme, pack: pack, item: item, selected: false, focused: false, side: side)
                } else {
                    DockSkinDestination(item: item, theme: theme, selected: false, focused: false, side: side, glyph: Desk.pt(13))
                }
            }
            .frame(width: side, height: side)
        }
    }
}

private struct FluxPrivacyPolicy: View {
    @Environment(\.dismiss) private var dismiss
    private static let publicURL = URL(string: "https://github.com/M4D135/FluxIPTV/blob/work/fluxiptv-web/docs/CONFIDENTIALITE.md")!

    private static let paragraphs: [String] = {
        guard let url = Bundle.main.url(forResource: "CONFIDENTIALITE", withExtension: "md"),
              let policy = try? String(contentsOf: url, encoding: .utf8) else { return [] }
        return policy.trimmingCharacters(in: .whitespacesAndNewlines)
            .components(separatedBy: "\n\n").filter { !$0.hasPrefix("# ") }
    }()

    var body: some View {
        VStack(alignment: .leading, spacing: Desk.pt(16)) {
            HStack {
                Text("Politique de confidentialité").font(.title).accessibilityAddTraits(.isHeader)
                Spacer()
                Button { dismiss() } label: { FluxSign("xmark", "Fermer") }
            }
            ScrollView {
                VStack(alignment: .leading, spacing: Desk.pt(16)) {
                    ForEach(Self.paragraphs, id: \.self) { paragraph in
                        if paragraph.hasPrefix("## ") {
                            Text(verbatim: String(paragraph.dropFirst(3))).font(.headline).accessibilityAddTraits(.isHeader)
                        } else {
                            Text((try? AttributedString(markdown: paragraph)) ?? AttributedString(paragraph))
                                .fixedSize(horizontal: false, vertical: true)
                                #if os(tvOS)
                                .fluxReachableLine()
                                #endif
                        }
                    }
                    #if os(tvOS)
                    Text(verbatim: Self.publicURL.absoluteString).font(.footnote).fluxReachableLine()
                    #else
                    Link("Version en ligne", destination: Self.publicURL)
                    #endif
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .padding()
        .fluxWindow(radius: Desk.pt(26))
        #if os(macOS)
        .frame(minWidth: 480, idealWidth: 640, minHeight: 360, idealHeight: 580)
        #endif
    }
}
