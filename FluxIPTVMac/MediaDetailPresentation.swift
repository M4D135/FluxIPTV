import SwiftUI
#if os(macOS)
import AppKit
#else
import UIKit
#endif

struct MediaDetailRemoteEvent: Equatable {
    let action: RemoteAction
    let token = UUID()
}

/// Links the sleeve picked in the catalogue to the case of its fiche, so that
/// the case leaves the shelf and comes forward instead of simply appearing.
struct MediaDetailHero {
    let namespace: Namespace.ID
    let id: String
}

/// A readable screen for one selected title. A trailer owns a separate session
/// and only starts after a visible countdown in this fiche.
struct MediaDetailPresentation: View {
    /// The full effects: without them a slow Apple TV is spared the blurred
    /// cover and the wide shadow of the sheet, drawn again while it opens.
    @FluxSetting(FluxAppearance.glassKey) private var richEffects = FluxAppearance.richDefault
    private var softens: Bool {
        #if os(tvOS)
        richEffects && FluxAppearance.systemGlass
        #else
        true
        #endif
    }
    let item: IPTVItem
    let details: IPTVDetails
    let close: () -> Void
    let play: () -> Void
    let playEpisode: (IPTVItem, [IPTVSeason]) -> Void
    /// The lists of the title; with the episode chosen here, for a series.
    let favorite: (IPTVItem?) -> Void
    let quickFavorite: () -> Void
    let isFavorite: Bool
    let remoteEvent: MediaDetailRemoteEvent?
    /// Fetched for this title only: portraits are never guessed from names.
    var credits = IPTVTitleCredits()
    /// What the source said of this title when it was asked about it alone:
    /// the picture and the sound of its stream, its country, its day.
    var info: IPTVTitleInfo? = nil
    /// Nil at a catalogue boundary; changing a title never wraps the list.
    var initialSeasons: [IPTVSeason] = []
    var initialSeasonNumber: Int? = nil
    var initialEpisodeID: String? = nil
    var suspended = false
    /// True for the hidden P8 mount (mission 0.9.64, 11/12 — « ameliore la
    /// fluidité sur les machines faibles », David) : the fiche instantiates
    /// its types at rest with its side effects off — no season asked, no
    /// trailer looked up or scheduled, no focus claimed. Its dummy title
    /// carries no picture and no address, so nothing loads and nothing is
    /// asked of the network. Never true in the fiche the desk opens.
    var preheating = false
    /// False while the fiche is still closing or has not opened yet. The desk
    /// keeps the catalogue behind it and animates between the two states.
    var expanded = true
    var hero: MediaDetailHero? = nil
    /// Another season chosen from the fiche itself.
    var seasonChanged: (Int) -> Void = { _ in }

    @EnvironmentObject private var library: IPTVLibrary
    @EnvironmentObject private var playback: PlaybackController
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.fluxRichMotion) private var richMotion
    @StateObject private var trailer = TrailerPreviewController()
    @State private var personalSheet = false
    @State private var automaticTrailerCancelled = false
    /// What was learnt on line about the trailer of this title (`TrailerFinder`).
    @State private var trailerPlan: TrailerPlan?
    @State private var seasons: [IPTVSeason] = []
    @State private var progress = SeasonProgress()
    // The same lookup serves the rail, the keys and the selected episode's facts.
    private final class EpisodePositions {
        private var previous: [IPTVItem] = []
        private var index: [String: Int] = [:]

        func position(_ id: String, in episodes: [IPTVItem]) -> Int? {
            if previous != episodes {
                index.removeAll(keepingCapacity: true)
                for (offset, episode) in episodes.enumerated() where index[episode.id] == nil {
                    index[episode.id] = offset
                }
            }
            previous = episodes
            return index[id]
        }
    }
    @State private var positions = EpisodePositions()
    @State private var selectedEpisodeID: String?
    /// The rail is to come to the selected episode, whose card took the place of another one.
    @State private var railAsked = 0
    /// What the episodes were last opened for.
    @State private var openedFor: String?
    @State private var seasonLoading = false
    @State private var seasonFailed = false
    @State private var seasonReload = UUID()
    @State private var expandedDescription = false
    @State private var descriptionChunk = 0
    @State private var descriptionChunkCount = 1
    @State private var castPage = 0
    @State private var castPageCount = 1
    @State private var focusedID = "play"
    @FocusState private var nativeFocus: String?
    @State private var startingPlayback = false
    @State private var handoffTask: Task<Void, Never>?
    @State private var handoffToken = UUID()
    /// True when the last episode selection came from the keyboard or remote;
    /// only then does the list scroll to it. A pointer never moves the list.
    @State private var keyboardSelection = false
    #if os(macOS)
    @State private var episodePointerPosition = NSEvent.mouseLocation
    @State private var compactSeriesShown = false
    #else
    private let compactSeriesShown = false
    #endif
    #if os(tvOS)
    /// Control that is being handed the remote, until it says it has it.
    @State private var claiming: String?
    @State private var focusTask: Task<Void, Never>?
    #endif

    init(item: IPTVItem, details: IPTVDetails, close: @escaping () -> Void,
         play: @escaping () -> Void, playEpisode: @escaping (IPTVItem, [IPTVSeason]) -> Void,
         favorite: @escaping (IPTVItem?) -> Void, quickFavorite: @escaping () -> Void, isFavorite: Bool, remoteEvent: MediaDetailRemoteEvent?,
         initialSeasons: [IPTVSeason] = [], initialSeasonNumber: Int? = nil,
         initialEpisodeID: String? = nil, suspended: Bool = false, automaticallyPreview: Bool = true,
         expanded: Bool = true, hero: MediaDetailHero? = nil,
         credits: IPTVTitleCredits = .init(), info: IPTVTitleInfo? = nil,
         seasonChanged: @escaping (Int) -> Void = { _ in }, preheating: Bool = false) {
        _automaticTrailerCancelled = State(initialValue: !automaticallyPreview)
        self.expanded = expanded
        self.hero = hero
        self.seasonChanged = seasonChanged
        self.item = item
        self.details = details
        self.close = close
        self.play = play
        self.playEpisode = playEpisode
        self.quickFavorite = quickFavorite
        self.favorite = favorite
        self.isFavorite = isFavorite
        self.remoteEvent = remoteEvent
        self.credits = credits
        titleCredits = credits.fillingMissing(from: IPTVTitleCredits(details: details))
        self.info = info
        self.initialSeasons = initialSeasons
        self.initialSeasonNumber = initialSeasonNumber
        self.initialEpisodeID = initialEpisodeID
        self.suspended = suspended
        self.preheating = preheating
        // The season shelf already has these episodes. Install them before
        // the first focus evaluation, so the restored episode's Play button
        // is enabled immediately instead of falling back to "Les saisons".
        let availableSeasons = item.isSeriesCollection ? initialSeasons : []
        let initialSeason = availableSeasons.first(where: { $0.number == initialSeasonNumber }) ?? availableSeasons.first
        let initialEpisode = initialSeason?.episodes.first(where: { $0.id == initialEpisodeID }) ?? initialSeason?.episodes.first
        _seasons = State(initialValue: availableSeasons)
        _selectedEpisodeID = State(initialValue: initialEpisode?.id)
    }

    private var selectedSeason: IPTVSeason? {
        seasons.first(where: { $0.number == initialSeasonNumber }) ?? seasons.first
    }
    private func seasonTitle(_ season: IPTVSeason?) -> String {
        guard let season else { return InterfaceLanguage.text("Épisodes") }
        return season.number == 0 ? InterfaceLanguage.text("Spéciaux") : InterfaceLanguage.format("Saison %@", String(season.number))
    }

    private var episodes: [IPTVItem] { selectedSeason?.episodes ?? [] }
    /// The lists of the title, with the episode chosen here: the dock can
    /// keep an episode as it keeps its series.
    private var personalControl: some View {
        control("personal", title: personalText("Ma bibliothèque", "My library"), icon: "books.vertical", iconOnly: true) {
            cancelAutomaticTrailer()
            personalSheet = true
        }
    }
    private func askFavorites() { favorite(item.isSeriesCollection ? selectedEpisode : nil) }
    private var selectedEpisode: IPTVItem? {
        let list = episodes
        guard let id = selectedEpisodeID, let index = positions.position(id, in: list) else { return list.first }
        return list[index]
    }
    private var synopsis: String {
        let value = details.synopsis?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return value.isEmpty ? InterfaceLanguage.text("Aucune description fournie pour ce titre.") : value
    }
    /// Read by seven parts of the fiche each time it is drawn: put together once.
    private let titleCredits: IPTVTitleCredits
    /// The first countries of the title, as its provider writes them.
    private var shownCountry: String? {
        let countries = TitleFacts.genres(info?.country, limit: 2)
        return countries.isEmpty ? nil : countries.joined(separator: ", ")
    }
    /// The picture and the sound of the stream: of the film, or of the
    /// episode chosen in a series.
    private var shownTechnical: [String] {
        guard item.isSeriesCollection else { return info?.technical ?? [] }
        return selectedEpisode.flatMap { selectedSeason?.technical[$0.id] } ?? []
    }
    /// A season with its own name: "Saison 2 — Livre Deux".
    private func namedSeason(_ season: IPTVSeason?) -> String {
        guard let name = season?.ownName, name.count <= 44 else { return seasonTitle(season) }
        return seasonTitle(season) + " — " + name
    }
    /// The summary of the title, then what its provider says of the season on screen.
    private var fullDescription: String {
        guard item.isSeriesCollection, let season = selectedSeason, let overview = TitleFacts.clean(season.overview) else { return synopsis }
        return synopsis + "\n\n" + namedSeason(season) + "\n" + overview
    }
    private var metadata: String {
        ([details.year, details.duration, details.genre, shownCountry] + shownTechnical).compactMap { value in
            guard let text = value?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty, text != "0" else { return nil }
            return text
        }.joined(separator: "  ·  ")
    }
    private var playbackTitle: String {
        guard item.isSeriesCollection else { return item.kind == .live ? "Regarder la chaîne" : "Voir le film" }
        guard let episode = selectedEpisode else { return "Choisir un épisode" }
        let season = episode.seasonNumber ?? selectedSeason?.number ?? 1
        let number = episodeNumber(episode)
        // An episode left on the way says so on the key that goes on with it.
        let resumable = playback.history.entries[episode.id]?.resumable == true
        return InterfaceLanguage.format(resumable ? "Reprendre S%lld · E%lld" : "Voir S%lld · E%lld", season, number)
    }
    private var selectionKey: String {
        "\(item.id)|\(initialSeasonNumber.map(String.init) ?? "")|\(initialEpisodeID ?? "")|\(seasonReload)|\(library.spoilerRevision)"
    }
    private var detailActionRow: [String] {
        var actions: [String] = []
        if !startingPlayback && (!item.isSeriesCollection || selectedEpisode != nil) { actions.append("play") }
        actions.append("favorite")
        if item.isSeriesCollection && canMarkWatched { actions.append("watched") }
        actions.append("description")
        if trailerFocusable { actions.append("trailer") }
        actions.append("personal")
        return actions
    }

    private var focusRows: [[String]] {
        if !item.isSeriesCollection {
            var rows = [["back"], detailActionRow]
            #if os(macOS) || os(tvOS)
            if castPageCount > 1 {
                rows.append((castPage > 0 ? ["cast-previous"] : [])
                            + (castPage + 1 < castPageCount ? ["cast-next"] : []))
            }
            #endif
            return rows
        }
        #if os(macOS)
        if !expandedDescription {
            return [["back"], detailActionRow]
        }
        #endif
        var playbackActions: [String] = []
        if !startingPlayback && (!item.isSeriesCollection || selectedEpisode != nil) { playbackActions.append("play") }
        if canMarkWatched { playbackActions.append("watched") }
        // One trailer for the whole series, next to what plays its episodes (10/12).
        if trailerFocusable { playbackActions.append("trailer") }
        var rows = [["back", "description", "favorite", "personal"], playbackActions]
        if seasonFailed { rows.append(["retry-episodes"]) }
        if !episodes.isEmpty { rows.append(episodes.map { "episode:\($0.id)" }) }
        return rows
    }

    /// P8 (mission 0.9.64, 11/12 — « ameliore la fluidité sur les machines
    /// faibles », David) : la piste AnyView (FLUX_P8_FICHE_ANYVIEW) a été mesurée
    /// sur l'Apple TV HD « Chambre » et retirée (P8-fin, section du 11/12 vers
    /// 23 h) — seule, elle gagnait 0,1 s, et avec la préchauffe elle ne gagne
    /// plus rien. Le corps rendu est la chaîne d'aujourd'hui, sans `if` ni
    /// AnyView : le contenu de la feuille, la présentation et la queue de
    /// comportements s'instancient dans une seule chaîne de modificateurs.
    var body: some View {
        sheetBehaviour(sheetPresentation(sheetContent))
            .onChange(of: library.personalDestination?.id) { _, id in if id != nil { personalSheet = false } }
            .fluxSheet(isPresented: $personalSheet) {
                PersonalLibraryPanel(library: library, playback: playback, item: item)
            }
    }

    /// The sheet itself: the whole description when it is open, else the
    /// reading of the title, drawn at the size of the desk.
    private var sheetContent: some View {
        ZStack {
            if expandedDescription {
                descriptionScreen
                    .transition(.opacity)
            } else {
                GeometryReader { geometry in
                    #if os(tvOS)
                    // A television always has the room of the desk sheet.
                    deskLayout(geometry.size)
                    #else
                    let metrics = MediaDetailMetrics(size: geometry.size, series: item.isSeriesCollection, safeAreaInsets: geometry.safeAreaInsets)
                    #if os(macOS)
                    if !item.isSeriesCollection || (geometry.size.width >= 900 && geometry.size.height >= 500) { deskLayout(geometry.size) }
                    else {
                        ZStack { compactSeries(metrics) }.opacity(expanded ? 1 : 0)
                    }
                    #else
                    ZStack {
                        backdrop
                        if item.isSeriesCollection { compactSeries(metrics) }
                        else if metrics.wide { wideLayout(metrics) }
                        else { narrowLayout(metrics) }
                    }
                    #endif
                    #endif
                }
                .transition(.opacity)
            }
        }
    }

    /// The presentation of the sheet: its frame, its ink and its one fade.
    private func sheetPresentation<Content: View>(_ content: Content) -> some View {
        content
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .foregroundStyle(.white)
        .preferredColorScheme(.dark)
        .animation(reduceMotion || !richMotion ? nil : .easeOut(duration: 0.18), value: expandedDescription)
    }

    /// The behaviour of the sheet: what it loads, what it answers to the
    /// remote and to the scene, and the focus it takes when it opens.
    private func sheetBehaviour<Content: View>(_ content: Content) -> some View {
        content
        .task(id: selectionKey) {
            guard !preheating else { return }
            await loadEpisodes()
        }
        .task(id: trailerScheduleKey) {
            guard !preheating else { return }
            scheduleTrailer()
        }
        .task(id: compactSeriesShown ? nil : trailerLookupKey) {
            guard !preheating, !compactSeriesShown else { return }
            await lookUpTrailer()
        }
        .onChange(of: initialSeasons) { _, value in
            guard !value.isEmpty else { return }
            // The episodes of the provider replace those the device kept: the one chosen stays
            // chosen, by its number if its provider names it otherwise.
            let chosen = selectedEpisode
            seasons = value
            if !episodes.contains(where: { $0.id == selectedEpisodeID }) {
                if compactSeriesShown { keyboardSelection = true }
                selectedEpisodeID = (episodes.first { $0.episodeNumber != nil && $0.episodeNumber == chosen?.episodeNumber && $0.seasonNumber == chosen?.seasonNumber }
                                     ?? episodes.first)?.id
            }
        }
        .onChange(of: playback.history.entries.count) { old, new in
            // A removed entry is absent from the completion changes reported by the library.
            guard new < old, !seasons.isEmpty, library.personalProfile.preferences.hideSpoilers else { return }
            seasons = library.presentedSeasons(seasons, of: item)
        }
        .onChange(of: SeasonControls(seasons: seasons, loading: seasonLoading, failed: seasonFailed)) { _, _ in
            repairSeasonFocus()
        }
        .onChange(of: titleCredits.cast.isEmpty) { _, empty in
            guard empty else { return }
            castPage = 0; castPageCount = 1
            if focusedID.hasPrefix("cast-") { setFocus(openingFocus) }
        }
        .onChange(of: remoteEvent) { _, event in
            guard let event else { return }
            handle(event.action)
        }
        .onChange(of: nativeFocus) { old, value in
            guard let value else { return }
            #if os(tvOS)
            // A control is being handed the remote: where the system rests
            // meanwhile is not a move of the user.
            if let claiming, value != claiming { return }
            // The pointer enters a column on the row it rests on.
            if !FluxPointerState.shared.isPointing(at: value), let selected = columnSelection(entering: value, from: old) {
                // The remote enters a column on what is selected there, not on
                // the row that happens to be the nearest.
                nativeFocus = selected
                return
            }
            #endif
            #if os(tvOS)
            if old != nil, focusedID != value, FluxPointerState.shared.isPointing(at: value) { cancelAutomaticTrailer() }
            #endif
            focusedID = value
            if value.hasPrefix("episode:") { selectedEpisodeID = String(value.dropFirst("episode:".count)) }
            #if os(tvOS)
            // Moving through the seasons shows each one's episodes at once.
            if value.hasPrefix("season:"), let number = Int(value.dropFirst("season:".count)) { chooseSeason(number) }
            #endif
        }
        .onChange(of: scenePhase) { _, phase in
            guard !preheating else { return }
            if phase != .active { suspendTrailer(); cancelHandoff() }
            #if os(tvOS)
            if phase == .active { claimFocus() } else { cancelFocusClaim() }
            #endif
        }
        .onChange(of: suspended) { _, value in
            guard !preheating else { return }
            if value { cancelHandoff(); suspendTrailer() }
            #if os(tvOS)
            // A panel above the fiche has closed: the remote returns to the
            // control it left.
            if value { cancelFocusClaim() } else { claimFocus() }
            #endif
        }
        #if os(tvOS)
        .onMoveCommand { _ in cancelAutomaticTrailer() }
        // The sheet fades in, and nothing invisible can take the remote: its
        // controls claim it once they show. Meanwhile the system has rested
        // the remote on the first control it found, which is not a move of
        // the user: the sheet opens on its own control all the same.
        .onChange(of: expanded) { _, value in
            // Closing, the sheet lets the remote go to the sleeve that takes
            // it back, and stops claiming it for one of its controls.
            guard value else { cancelFocusClaim(); return }
            focusedID = openingFocus
            claimFocus()
        }
        #endif
        .onChange(of: trailer.isPresented) { _, shown in
            if shown { automaticTrailerCancelled = true }
        }
        // The whole description takes the place of the picture: the trailer
        // went on behind it, heard and not seen.
        .onChange(of: expandedDescription) { _, shown in
            if shown, trailer.isPresented { returnFromTrailer() }
        }
        .onChange(of: trailer.phase) { _, phase in
            if phase == .finished { returnFromTrailer() }
        }
        .onAppear {
            guard !preheating else { return }
            setFocus(openingFocus)
            #if os(tvOS)
            if expanded { claimFocus() }
            #endif
        }
        .onDisappear {
            #if os(tvOS)
            cancelFocusClaim()
            #endif
            cancelHandoff()
            trailer.stop()
        }
    }

    #if !os(tvOS)
    private var backdrop: some View {
        GeometryReader { geometry in
            ZStack {
                Color(red: 0.025, green: 0.035, blue: 0.055)
                if let url = item.backdropURL ?? item.logoURL {
                    ArtworkView(url: url, fit: false) { Color.clear }
                        .frame(width: geometry.size.width, height: geometry.size.height)
                        .clipped()
                }
                LinearGradient(colors: [.black.opacity(0.52), .black.opacity(0.12), .clear], startPoint: .leading, endPoint: .trailing)
                RadialGradient(colors: [.cyan.opacity(0.07), .clear], center: .topTrailing, startRadius: 0, endRadius: geometry.size.width * 0.7)
            }
        }.ignoresSafeArea().allowsHitTesting(false).accessibilityHidden(true)
    }

    private func compactSeries(_ metrics: MediaDetailMetrics) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            topBar(compact: true)
            Text(item.name).font(.title2.bold()).lineLimit(2)
            if seasons.count > 1 {
                Picker("Saison", selection: Binding(get: { selectedSeason?.number ?? 1 }, set: seasonChanged)) {
                    ForEach(seasons) { season in
                        Text(seasonTitle(season)).tag(season.number)
                    }
                }.pickerStyle(.menu)
                .focused($nativeFocus, equals: "season:\(selectedSeason?.number ?? 1)")
            } else if let season = selectedSeason {
                Text(seasonTitle(season)).font(.headline)
            }
            if episodes.isEmpty { Text("Aucun épisode disponible.") }
            ScrollViewReader { reader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 8) {
                        ForEach(episodes) { episode in
                            episodeButton(episode, metrics: metrics)
                        }
                    }
                }
                .onAppear { if let id = selectedEpisode?.id { reader.scrollTo(id, anchor: .center) } }
                .onChange(of: selectedEpisodeID) { _, id in
                    guard keyboardSelection, let id else { return }
                    reader.scrollTo(id, anchor: .center)
                }
            }
        }
        .padding(.horizontal, metrics.horizontalPadding).padding(.vertical, metrics.verticalPadding)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        #if os(macOS)
        .onAppear {
            guard !preheating else { return }
            // This layout has no surface for a trailer.
            compactSeriesShown = true
            trailer.stop()
            if !["back", "favorite", "personal"].contains(focusedID), !focusedID.hasPrefix("episode:") {
                setFocus(openingFocus)
            }
        }
        .onDisappear { compactSeriesShown = false }
        #endif
    }

    private func wideLayout(_ metrics: MediaDetailMetrics) -> some View {
        VStack(alignment: .leading, spacing: metrics.gap) {
            topBar(compact: false)
                .frame(height: metrics.headerHeight)
            HStack(alignment: .top, spacing: metrics.gap * 1.4) {
                ScrollView { titleInformation(metrics) }
                    .frame(width: metrics.informationWidth, height: metrics.mainHeight, alignment: .topLeading)
                caseSection(metrics)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            }.frame(height: metrics.mainHeight)
            if item.isSeriesCollection { episodeSection(metrics).frame(height: metrics.episodeHeight) }
            controlsHint.frame(height: metrics.hintHeight)
        }
        .padding(.horizontal, metrics.horizontalPadding)
        .padding(.vertical, metrics.verticalPadding)
    }

    private func narrowLayout(_ metrics: MediaDetailMetrics) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                topBar(compact: true)
                if !item.isSeriesCollection { caseSection(metrics) }
                titleInformation(metrics)
                if item.isSeriesCollection {
                    caseSection(metrics)
                    episodeSection(metrics).frame(height: metrics.episodeHeight)
                }
                controlsHint
            }.padding(.horizontal, metrics.horizontalPadding).padding(.vertical, metrics.verticalPadding)
        }
    }

    private func topBar(compact: Bool) -> some View {
        HStack(spacing: 18) {
            control("back", title: item.isSeriesCollection ? "Retour aux séries" : "Retour", icon: "chevron.left", action: dismiss)
            if !compact {
                Text(LocalizedStringKey(item.isSeriesCollection ? "SÉRIE" : item.kind == .live ? "EN DIRECT" : "CINÉMA"))
                    .font(.system(size: 13, weight: .bold))
                    .tracking(2.2).foregroundStyle(.white.opacity(0.65))
            }
            Spacer(minLength: 4)
            if !compact, item.isSeriesCollection { descriptionControl }
            control("favorite", title: isFavorite ? InterfaceLanguage.text("Dans les favoris") : InterfaceLanguage.text("Favoris"), icon: isFavorite ? "star.fill" : "star", action: askFavorites)
            personalControl
        }
    }

    private func titleInformation(_ metrics: MediaDetailMetrics) -> some View {
        VStack(alignment: .leading, spacing: metrics.informationGap) {
            Text(item.name)
                .font(.system(size: metrics.titleSize, weight: .bold, design: .rounded))
                .tracking(-0.6).lineLimit(metrics.titleLines).fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
            if !metadata.isEmpty {
                Text(metadata).font(.system(size: metrics.metadataSize, weight: .medium))
                    .foregroundStyle(.cyan.opacity(0.95)).lineLimit(metrics.metadataLines)
            }
            if !item.isSeriesCollection {
                ScrollView(.horizontal) {
                    HStack(spacing: 8) {
                        playbackControl
                        trailerControlWithStatus
                    }
                    .padding(.vertical, 3)
                }
                .scrollIndicators(.hidden)
            }
            Text(synopsis)
                .font(.system(size: metrics.bodySize)).lineSpacing(6)
                .foregroundStyle(.white.opacity(0.9))
                .lineLimit(item.isSeriesCollection ? metrics.synopsisLines : nil)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityIdentifier("media-detail-synopsis")
            if !metrics.wide, item.isSeriesCollection { descriptionControl }
            if metrics.wide { Spacer(minLength: 0) }
            if item.isSeriesCollection { HStack(spacing: 8) { playbackControl; watchedControl } }
            if !item.isSeriesCollection {
                filmCrew
                if !titleCredits.cast.isEmpty {
                    ScrollView(.horizontal) {
                        HStack(alignment: .top, spacing: 18) {
                            ForEach(Array(titleCredits.cast.enumerated()), id: \.element.id) { index, person in
                                castPortrait(person, index: index, width: 108, imageHeight: 126)
                            }
                        }.padding(.vertical, 4)
                    }
                    .accessibilityIdentifier("media-detail-cast")
                }
            }
        }
    }
    #endif

    private var descriptionControl: some View {
        control("description", title: "Description complète", icon: "text.alignleft") {
            descriptionChunk = 0; expandedDescription = true; setFocus("description-back")
        }
    }

    /// The selected episode, marked by hand as watched or not (David, 9/12).
    @ViewBuilder private var watchedControl: some View {
        if item.isSeriesCollection, let episode = selectedEpisode {
            let seen = playback.history.entries[episode.id]?.completed == true
            control("watched", title: seen ? "Marquer comme non vu" : "Marquer comme vu",
                    icon: seen ? "checkmark.circle.fill" : "checkmark.circle", iconOnly: true) { toggleWatched() }
        }
    }
    private var canMarkWatched: Bool { item.isSeriesCollection && selectedEpisode != nil }
    private func toggleWatched() {
        guard let episode = selectedEpisode else { return }
        playback.setWatched(episode.id, playback.history.entries[episode.id]?.completed != true)
    }
    private var playbackControl: some View {
        control("play", title: startingPlayback ? "Ouverture…" : playbackTitle, icon: "play.fill", primary: true, action: startPlayback)
            .disabled(startingPlayback || (item.isSeriesCollection && selectedEpisode == nil))
    }
    #if !os(tvOS)
    private func caseSection(_ metrics: MediaDetailMetrics) -> some View {
        Group {
            if item.isSeriesCollection { MediaDetailCaseArtwork(item: item, year: details.year ?? item.details.year) }
            else { filmMedia }
        }
            .frame(height: metrics.caseHeight)
            .frame(maxWidth: .infinity)
    }

    private func episodeSection(_ metrics: MediaDetailMetrics) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(seasonTitle(selectedSeason))
                    .font(.system(size: metrics.bodySize, weight: .bold)).accessibilityAddTraits(.isHeader)
                if !episodes.isEmpty { Text("\(episodes.count) épisodes").font(.system(size: metrics.metadataSize)).foregroundStyle(.white.opacity(0.65)) }
            }
            if seasonLoading {
                HStack(spacing: 12) { ProgressView(); Text("Chargement des épisodes…") }.font(.headline)
            } else if seasonFailed {
                control("retry-episodes", title: "Réessayer les épisodes", icon: "arrow.clockwise") { seasonReload = UUID() }
            } else if episodes.isEmpty {
                Text("Aucun épisode fourni pour cette saison.").foregroundStyle(.secondary)
            } else {
                ScrollViewReader { reader in
                    ScrollView(.horizontal) {
                        LazyHStack(alignment: .top, spacing: 14) {
                            ForEach(episodes) { episode in episodeButton(episode, metrics: metrics) }
                        }.padding(.vertical, 4).padding(.horizontal, 4)
                    }
                    // macOS may still reserve a mouse scroller with .hidden.
                    // Keep the full card height; arrows/focus scroll this row.
                    .scrollIndicators(.never)
                    .task(id: selectedEpisodeID) {
                        await Task.yield()
                        guard !Task.isCancelled, let id = selectedEpisodeID else { return }
                        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.18)) { reader.scrollTo("episode:\(id)", anchor: .center) }
                    }
                }
            }
        }
    }

    private func episodeButton(_ episode: IPTVItem, metrics: MediaDetailMetrics) -> some View {
        let id = "episode:\(episode.id)"
        let selected = episode.id == selectedEpisodeID
        let highlighted = focusedID == id
        let number = episodeNumber(episode)
        return Button {
            selectedEpisodeID = episode.id; setFocus(id); startPlayback()
        } label: {
            VStack(alignment: .leading, spacing: 9) {
                HStack(alignment: .top, spacing: 12) {
                    ArtworkView(url: episode.backdropURL ?? episode.logoURL ?? item.logoURL, fit: false) {
                        Image(systemName: "play.rectangle").font(.title).foregroundStyle(.white.opacity(0.5))
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    }
                    .frame(width: metrics.episodeThumbnailHeight * 16 / 9, height: metrics.episodeThumbnailHeight)
                    .clipped().clipShape(RoundedRectangle(cornerRadius: 10))
                    VStack(alignment: .leading, spacing: 7) {
                        HStack(spacing: 8) {
                            Text("Épisode \(number)").font(.system(size: metrics.episodeLabelSize, weight: .bold)).foregroundStyle(.cyan)
                            if selected { Image(systemName: "play.fill").font(.system(size: metrics.metadataSize - 3)).foregroundStyle(.white) }
                        }.lineLimit(1)
                        if let duration = episode.details.duration, !duration.isEmpty {
                            Text(duration).font(.system(size: metrics.metadataSize - 2)).foregroundStyle(.white.opacity(0.7)).lineLimit(1)
                        }
                    }
                    Spacer(minLength: 0)
                }
                Text(episode.name).font(.system(size: metrics.metadataSize, weight: .semibold))
                    .lineLimit(2).frame(maxWidth: .infinity, alignment: .leading)
                let history = playback.history.entries[episode.id]
                if let history, history.resumable { ProgressView(value: history.fraction).tint(.cyan).frame(height: 3) }
                if history?.completed == true { Label("Vu", systemImage: "checkmark.circle.fill").font(.caption.bold()) }
            }
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .topLeading)
            .fluxWindow(radius: 16)
            .overlay { if highlighted { FluxSelectionFrame(radius: 16) } }
            .animation(reduceMotion || !richMotion ? nil : .easeOut(duration: 0.16), value: highlighted)
        }
        .buttonStyle(MediaDetailEpisodeStyle(highlighted: highlighted))
        #if os(macOS)
        .focusable()
        #endif
        .focused($nativeFocus, equals: id)
        #if !os(tvOS)
        .focusEffectDisabled()
        #endif
        #if os(tvOS)
        .fluxPointerTarget(id, $nativeFocus)
        #endif
        .id(id)
        .accessibilityIdentifier("media-detail-episode-\(episode.id)")
        .accessibilityLabel("Épisode \(number), \(episode.name)")
        .accessibilityHint("Lire cet épisode.")
        #if os(macOS)
        .onContinuousHover { pointAtEpisode(episode, phase: $0) }
        #else
        .onHover { inside in if inside { focusedID = id; selectedEpisodeID = episode.id } }
        #endif
    }
    #endif

    private var controlsHint: some View {
        Text("Directions : choisir  ·  Valider : ouvrir  ·  Lecture : regarder  ·  Retour : fermer")
            .font(.system(size: Desk.tv(20), weight: .medium))
            .foregroundStyle(.white.opacity(0.62))
            .frame(maxWidth: .infinity, alignment: .center)
            .accessibilityIdentifier("media-detail-keys")
    }

    private func control(_ id: String, title: String, icon: String, primary: Bool = false, iconOnly: Bool = false, disabled: Bool = false, action: @escaping () -> Void) -> some View {
        FluxHoldButton(hold: id == "favorite" ? quickFavorite : nil, action: { cancelAutomaticTrailer(); setFocus(id); action() }) {
            Group {
                if iconOnly { Image(systemName: icon).accessibilityLabel(LocalizedStringKey(title)) }
                else {
                    // Only the star of the favourites is yellow: "favoris pas
                    // en jaune on confond avec ce qui est selectionné, que
                    // l'etoile" (David, 3/12).
                    Label {
                        Text(LocalizedStringKey(title))
                    } icon: {
                        if id == "favorite" { Image(systemName: icon).foregroundStyle(FluxStarStyle(selected: focusedID == id)) }
                        else { Image(systemName: icon) }
                    }.lineLimit(1)
                }
            }
            #if os(tvOS)
            .background(focusReport(id))
            #endif
        }
            .buttonStyle(MediaDetailControlStyle(highlighted: focusedID == id, primary: primary, compact: iconOnly, roomy: id == "favorite"))
            #if os(macOS)
            .focusable()
            #endif
            .focused($nativeFocus, equals: id)
            .focusEffectDisabled()
            .disabled(disabled)
            #if os(tvOS)
            .fluxPointerTarget(id, $nativeFocus)
            #endif
            .id(id)
            .accessibilityIdentifier("media-detail-\(id)")
            #if os(tvOS) && FLUX_CATALOG_UI_TESTING
            .background(TVCatalogControlFrameProbe(identifier: "media-detail-\(id)", disabled: disabled).allowsHitTesting(false))
            #elseif os(macOS) && FLUX_CATALOG_UI_TESTING
            .background(CatalogDetailControlFrameProbe(identifier: "media-detail-\(id)", disabled: disabled).allowsHitTesting(false))
            #endif
            #if !os(tvOS)
            .onHover { inside in
                if inside {
                    if focusedID != id { cancelAutomaticTrailer() }
                    focusedID = id
                }
            }
            #endif
    }

    /// The largest size that still holds the whole text on one screen, or the
    /// smallest with scrolling when even it overflows (David, 4/12 : « pas de
    /// multipage »). Measured with the renderer's own metrics.
    private static func fittedDescriptionSize(_ text: String, width: CGFloat, height: CGFloat,
                                              textSize: CGFloat, lineSpacing: CGFloat) -> (size: CGFloat, scrollable: Bool) {
        let smallest = textSize * 0.6
        var size = textSize
        while size > smallest + 0.5 {
            if MediaDetailReading.singlePage(text, width: width, height: height, fontSize: size, lineSpacing: lineSpacing) { return (size, false) }
            size -= textSize * 0.08
        }
        if MediaDetailReading.singlePage(text, width: width, height: height, fontSize: smallest, lineSpacing: lineSpacing) { return (smallest, false) }
        return (smallest, true)
    }

    private var descriptionScreen: some View {
        GeometryReader { geometry in
            // The summary of the title, then what its provider says of the season on screen.
            let synopsis = fullDescription
            // What a television shows, at the size of the window of a Mac.
            let titleSize = Desk.tv(44)
            let textSize = Desk.tv(30)
            let contentWidth = Desk.tv(1500)
            let wide = true
            let padding = wide ? Desk.tv(60) : 24
            let inset = Desk.pt(12)
            let lineSpacing = Desk.tv(10)
            let textWidth = min(geometry.size.width - 2 * inset, contentWidth) - 2 * padding
            let room = max(textSize * 2, geometry.size.height - 2 * (padding + inset) - titleSize * 1.7 - Desk.tv(60))
            let fitted = Self.fittedDescriptionSize(synopsis, width: textWidth, height: room, textSize: textSize, lineSpacing: lineSpacing)
            let chunks = fitted.scrollable
                ? MediaDetailReading.pages(synopsis, width: textWidth, height: room / 3, navigationHeight: 0, fontSize: fitted.size, lineSpacing: lineSpacing)
                : [synopsis]
            let chunk = min(descriptionChunk, max(0, chunks.count - 1))
            VStack(alignment: .leading, spacing: Desk.tv(28)) {
                HStack {
                    control("description-back", title: "Retour à la fiche", icon: "chevron.left", action: closeDescription)
                    Spacer()
                }
                Text(item.name).font(.system(size: titleSize, weight: .bold)).lineLimit(2)
                Group {
                    if fitted.scrollable {
                        Text(chunks[chunk])
                            .font(.system(size: fitted.size)).lineSpacing(lineSpacing)
                            .foregroundStyle(.white.opacity(0.94))
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .accessibilityIdentifier("media-detail-description-text")
                    } else {
                        Text(synopsis)
                            .font(.system(size: fitted.size)).lineSpacing(lineSpacing)
                            .foregroundStyle(.white.opacity(0.94))
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .accessibilityIdentifier("media-detail-description-text")
                    }
                }.frame(maxHeight: .infinity, alignment: .topLeading)
                Text(fitted.scrollable ? InterfaceLanguage.text("Haut / Bas : faire défiler  ·  Retour : retrouver la fiche") : InterfaceLanguage.text("Retour : retrouver la fiche"))
                    .font(.system(size: textSize * 0.6)).foregroundStyle(.white.opacity(0.65)).frame(maxWidth: .infinity)
            }
            .padding(padding)
            .frame(maxWidth: contentWidth, maxHeight: .infinity)
            .fluxWindow(radius: Desk.tv(26))
            .padding(inset)
            .frame(maxWidth: .infinity)
            #if os(macOS) || os(tvOS)
            .background(fullScreenBackdrop)
            #else
            .background(backdrop)
            #endif
            .onChange(of: chunks.count, initial: true) { _, value in
                descriptionChunkCount = value
                descriptionChunk = min(descriptionChunk, value - 1)
            }
        }
        #if os(tvOS)
        .onMoveCommand { direction in
            switch direction {
            case .up: descriptionChunk = max(0, descriptionChunk - 1)
            case .down: descriptionChunk = min(descriptionChunkCount - 1, descriptionChunk + 1)
            default: break
            }
        }
        #endif
    }

    private func loadEpisodes() async {
        guard item.isSeriesCollection else { seasons = []; return }
        seasonLoading = initialSeasons.isEmpty; seasonFailed = false
        do {
            let result: [IPTVSeason]
            if initialSeasons.isEmpty || library.personalProfile.preferences.hideSpoilers { result = try await library.seasons(for: item) }
            else { result = initialSeasons }
            guard !Task.isCancelled else { return }
            seasons = result; seasonLoading = false
            // An episode marked as seen changes what the others say of
            // themselves: the one chosen stays chosen.
            let opening = "\(item.id)|\(initialSeasonNumber.map(String.init) ?? "")|\(initialEpisodeID ?? "")"
            if openedFor == opening, episodes.contains(where: { $0.id == selectedEpisodeID }) { return }
            openedFor = opening
            // The episode asked for; else the one to go on with in this season.
            if compactSeriesShown { keyboardSelection = true }
            selectedEpisodeID = episodes.first(where: { $0.id == initialEpisodeID })?.id
                ?? playback.history.episodeToResume(among: episodes.map(\.id)) ?? episodes.first?.id
        } catch {
            guard !Task.isCancelled else { return }
            seasonLoading = false; seasonFailed = true
        }
    }
    private struct SeasonControls: Equatable {
        let seasons: [IPTVSeason]
        let loading: Bool, failed: Bool
    }

    // Retry, a season or its last visible episode may have disappeared.
    private func repairSeasonFocus() {
        guard !seasonLoading else { return }
        let target: String
        if focusedID == "retry-episodes", !seasonFailed {
            target = openingFocus
        } else if focusedID.hasPrefix("episode:") {
            target = seasonFailed && !compactSeriesShown ? "retry-episodes"
                : selectedEpisode.map { "episode:" + $0.id } ?? openingFocus
        } else if focusedID.hasPrefix("season:") {
            if compactSeriesShown && seasons.count < 2 { target = openingFocus }
            else {
                if let number = Int(focusedID.dropFirst("season:".count)), seasons.contains(where: { $0.number == number }) { return }
                target = selectedSeason.map { "season:\($0.number)" } ?? openingFocus
            }
        } else if (focusedID == "watched" || focusedID == "play"), selectedEpisode == nil {
            target = openingFocus
        } else { return }
        guard focusedID != target else { return }
        guard expanded, !suspended, !personalSheet, scenePhase == .active else { focusedID = target; return }
        setFocus(target)
        #if os(tvOS)
        if target.hasPrefix("episode:") { railAsked &+= 1 }
        claimFocus()
        #endif
    }

    private func setFocus(_ id: String) {
        #if os(macOS)
        episodePointerPosition = NSEvent.mouseLocation
        #endif
        focusedID = id
        nativeFocus = id
    }

    #if os(macOS)
    private func pointAtEpisode(_ episode: IPTVItem, phase: HoverPhase) {
        guard case .active = phase else { return }
        let position = NSEvent.mouseLocation
        // Opening or scrolling a season can slide another episode under a resting pointer.
        guard position != episodePointerPosition else { return }
        episodePointerPosition = position
        let id = "episode:\(episode.id)"
        guard selectedEpisodeID != episode.id || focusedID != id else { return }
        keyboardSelection = false
        focusedID = id
        selectedEpisodeID = episode.id
    }
    #endif
    /// The control that a fiche opens on: what plays the title, or Back
    /// while a series has no episode to play yet.
    private var openingFocus: String {
        if compactSeriesShown { return selectedEpisode.map { "episode:" + $0.id } ?? "back" }
        return item.isSeriesCollection && selectedEpisode == nil ? "back" : "play"
    }
    #if os(tvOS)
    private func cancelFocusClaim() {
        focusTask?.cancel()
        focusTask = nil
        claiming = nil
    }

    /// Gives the remote to the selected control, again while the system
    /// declines it: a control that is still appearing cannot take the
    /// focus, and a request the system declined still reads as granted.
    /// Between two requests the system rests the remote on the first
    /// control it finds, which must not be read as a move of the user:
    /// the request is held until the control itself says it has the remote.
    private func claimFocus() {
        cancelFocusClaim()
        guard expanded, !suspended, scenePhase == .active else { return }
        let id = focusedID
        claiming = id
        focusTask = Task { @MainActor in
            for _ in 0..<12 {
                await Task.yield()
                guard !Task.isCancelled, claiming == id, focusedID == id else { break }
                if FluxFocusLedger.shared.real == "fiche-" + id { break }
                nativeFocus = nil
                await Task.yield()
                guard !Task.isCancelled, claiming == id, focusedID == id else { break }
                nativeFocus = id
                try? await Task.sleep(nanoseconds: 100_000_000)
            }
            guard !Task.isCancelled else { return }
            claiming = nil
            focusTask = nil
        }
    }
    /// A control of the fiche says when it really has the remote.
    private func focusReport(_ id: String) -> some View {
        DeskFocusReport { focused in
            FluxFocusLedger.shared.report("fiche-" + id, focused: focused)
            if focused, claiming == id { cancelFocusClaim() }
        }
    }
    #endif
    private func closeDescription() {
        expandedDescription = false
        setFocus("description")
    }
    private func cancelHandoff() { handoffToken = UUID(); handoffTask?.cancel(); handoffTask = nil; startingPlayback = false }
    private func dismiss() { cancelHandoff(); cancelAutomaticTrailer(); trailer.stop(); close() }
    private func startPlayback() {
        guard !startingPlayback, !suspended else { return }
        let episode = selectedEpisode, allSeasons = seasons
        guard !item.isSeriesCollection || episode != nil else { return }
        cancelAutomaticTrailer(); trailer.stop()
        startingPlayback = true
        let token = UUID(); handoffToken = token
        handoffTask = Task { @MainActor in
            // Coalesce the button/remote event before handing the selected
            // title to the main player after the trailer has released its decoder.
            await Task.yield()
            guard !Task.isCancelled, handoffToken == token else { return }
            if let episode, item.isSeriesCollection { playEpisode(episode, allSeasons) }
            else { play() }
            startingPlayback = false; handoffTask = nil
        }
    }
    private func handle(_ action: RemoteAction) {
        guard !personalSheet, !suspended, scenePhase == .active else { return }
        cancelAutomaticTrailer()
        if expandedDescription {
            switch action {
            case .back, .home: closeDescription()
            case .up, .rewind: descriptionChunk = max(0, descriptionChunk - 1)
            case .down, .forward: descriptionChunk = min(descriptionChunkCount - 1, descriptionChunk + 1)
            case .left, .right: setFocus("description-back")
            case .select: closeDescription()
            default: break
            }
            return
        }
        #if os(macOS)
        if item.isSeriesCollection, [.up, .down, .left, .right].contains(action) { deskSeriesMove(action); return }
        if action == .select, focusedID.hasPrefix("season:"), let number = Int(focusedID.dropFirst("season:".count)) {
            enterSeason(number); return
        }
        #endif
        switch action {
        case .back, .home: dismiss()
        case .playPause: if trailer.isPresented { trailer.togglePlayback() } else { startPlayback() }
        case .up, .down, .left, .right:
            if let target = RemoteNavigation.move(from: focusedID, action: action, rows: focusRows) {
                setFocus(target)
                if target.hasPrefix("episode:") { selectedEpisodeID = String(target.dropFirst("episode:".count)) }
            }
        case .select:
            switch focusedID {
            case "back": dismiss()
            case "personal": cancelAutomaticTrailer(); personalSheet = true
            case "favorite": askFavorites()
            case "watched": toggleWatched()
            case "trailer": operateTrailer()
            case "cast-previous": moveCast(-1)
            case "cast-next": moveCast(1)
            case "description": descriptionChunk = 0; expandedDescription = true; setFocus("description-back")
            case "retry-episodes": if seasonFailed { seasonReload = UUID() }
            default: startPlayback()
            }
        default: break
        }
    }

    private func moveCast(_ delta: Int) {
        guard castPageCount > 1 else { setFocus(openingFocus); return }
        castPage = max(0, min(castPageCount - 1, castPage + delta))
        if focusedID == "cast-next", castPage + 1 >= castPageCount { setFocus("cast-previous") }
        if focusedID == "cast-previous", castPage == 0 { setFocus("cast-next") }
        #if os(tvOS)
        claimFocus()
        #endif
    }

    /// What the provider names as the trailer of this title.
    private var providerTrailer: TrailerPreviewRoute {
        let url = details.trailerURL ?? item.details.trailerURL
        #if FLUX_CATALOG_UI_TESTING
        // The UI bench supplies only its own local movie, never a remote URL.
        if let url, url.isFileURL { return .native(url) }
        #endif
        return TrailerPreviewRoute.resolve(url)
    }

    /// The trailers known at this moment, the best first (`TrailerPlan`).
    /// None: the fiche offers none, and never the film itself in its place.
    private var trailerRoutes: [TrailerPreviewRoute] {
        let provider = providerTrailer
        var plan = trailerPlan ?? TrailerPlan(provider: provider)
        plan.provider = provider
        return plan.routes(playsYouTube: TrailerPreviewController.playsYouTube, interface: trailerLanguage)
            .filter(TrailerPreviewController.supports)
    }
    private var hasTrailer: Bool { !trailerRoutes.isEmpty || trailer.isPresented }

    private var trailerLanguage: String {
        let language = InterfaceLanguage.current
        return TrailerLanguages.preferred(interface: language, device: []).first ?? "en"
    }

    /// The countdown starts again when the title, its trailer as the provider
    /// names it or the state of the fiche changes, and starts when a first
    /// trailer becomes known. What is learnt on line meanwhile does not start
    /// it again: it plays the best one known when it ends.
    private var trailerScheduleKey: String {
        "\(item.id)|\((details.trailerURL ?? item.details.trailerURL)?.absoluteString ?? "")|\(expanded)|\(suspended)|\(scenePhase == .active)|\(automaticTrailerCancelled)|\(compactSeriesShown)|\(!trailerRoutes.isEmpty)"
    }

    private func scheduleTrailer() {
        guard item.kind == .movie || item.isSeriesCollection, expanded, !suspended, scenePhase == .active,
              !automaticTrailerCancelled, !expandedDescription, !compactSeriesShown,
              !trailerRoutes.isEmpty else { trailer.cancelCountdown(); return }
        trailer.schedule { trailerRoutes }
    }

    // The provider may identify the film after the fiche opens, without
    // changing the trailer address. A season change keeps the same series.
    private struct TrailerLookupKey: Equatable {
        let id: String, name: String, language: String
        let originalTitle: String?, year: String?, tmdbID: String?
        let trailer: URL?
        let series: Bool, expanded: Bool
    }

    private var trailerLookupKey: TrailerLookupKey {
        TrailerLookupKey(id: item.id, name: item.name, language: trailerLanguage,
                         originalTitle: details.originalTitle ?? item.details.originalTitle,
                         year: details.year ?? item.details.year, tmdbID: details.tmdbID ?? item.details.tmdbID,
                         trailer: details.trailerURL ?? item.details.trailerURL, series: item.isSeriesCollection, expanded: expanded)
    }

    private func lookUpTrailer() async {
        guard !Task.isCancelled else { return }
        if trailerPlan != nil { trailerPlan = nil }
        guard item.kind == .movie || item.isSeriesCollection, expanded, TrailerFinder.enabled else { return }
        let provider = providerTrailer
        if case .native = provider { return }
        try? await Task.sleep(nanoseconds: 350_000_000)
        guard !Task.isCancelled else { return }
        let key = trailerLookupKey
        let film = TrailerFilm(name: key.name, originalTitle: key.originalTitle,
                               year: TrailerTitleMatch.year(in: key.year ?? "") ?? TrailerTitleMatch.bracketedYear(ofCatalogueName: key.name),
                               tmdbID: key.tmdbID, series: key.series)
        await TrailerFinder.shared.follow(provider: provider, film: film, interfaceLanguage: key.language,
                                          playsYouTube: TrailerPreviewController.playsYouTube) { plan in
            if trailerPlan != plan { trailerPlan = plan }
        }
        // The search is over, even when the network answered nothing: the key
        // no longer says that it looks.
        if !Task.isCancelled, trailerPlan == nil { trailerPlan = TrailerPlan(provider: provider) }
    }

    private func cancelAutomaticTrailer() {
        if !automaticTrailerCancelled { automaticTrailerCancelled = true }
        trailer.cancelCountdown()
    }

    private func suspendTrailer() {
        returnFromTrailer()
    }

    private func operateTrailer() {
        guard !compactSeriesShown else { return }
        // As the key says it, « Revoir la jaquette »: after a trailer that did
        // not answer, it tried the same one again and nothing left it.
        if trailer.isPresented { returnFromTrailer(); return }
        cancelAutomaticTrailer()
        // Every trailer plays inside the fiche, never in an application opened
        // outside (« jamais d'ouverture YouTube externe », David 6/12): with no
        // playable route the key stays dimmed and says there is none.
        trailer.start(trailerRoutes)
    }

    private func returnFromTrailer() {
        cancelAutomaticTrailer()
        trailer.stop()
    }

    /// The key of the trailer: it plays, it returns to the sleeve, or it
    /// retries a failure. While the search runs, or when there is none, the
    /// same key stays in the row, dimmed and out of the remote's way (4/12).
    private var trailerControl: some View {
        return control("trailer", title: trailerTitle, icon: trailer.isPresented ? "photo" : "play.rectangle", disabled: !trailerFocusable, action: operateTrailer)
            .opacity(trailerFocusable ? 1 : 0.45)
    }

    /// The name of the trailer key: it returns to the sleeve while the
    /// trailer plays, retries a failure, and says plainly that there is none
    /// once the search is over without a trailer (David, 4/12).
    private var trailerTitle: String {
        if trailer.isPresented { return "Revoir la jaquette" }
        if trailer.phase == .failed { return "Réessayer" }
        if hasTrailer || trailerSearching { return "Bande-annonce" }
        return "Pas de bande-annonce"
    }

    /// The key takes the remote once a trailer exists or plays.
    private var trailerFocusable: Bool { hasTrailer || trailer.isPresented }

    /// True while the fiche asks the archive for a trailer and knows nothing yet.
    private var trailerSearching: Bool {
        guard item.kind == .movie || item.isSeriesCollection, trailerPlan == nil, !hasTrailer, !trailer.isPresented,
              TrailerFinder.enabled, expanded, !suspended, scenePhase == .active else { return false }
        if case .native = providerTrailer { return false }
        return true
    }

    /// The key of the trailer and what it waits for. The countdown runs
    /// along the foot of the key itself: next to it, with its seconds, it
    /// took the room of the name of the key, which the Apple TV of David
    /// wrote "Extrai…" (2/12).
    private var trailerControlWithStatus: some View {
        return HStack(spacing: Desk.tv(10)) {
            trailerControl
                .overlay(alignment: .bottom) {
                    if let started = trailer.countdownStartedAt {
                        MediaTrailerCountdown(startedAt: started, onPlate: focusedID == "trailer")
                            .padding(.horizontal, Desk.tv(14)).padding(.bottom, Desk.tv(5))
                            .allowsHitTesting(false)
                    }
                }
                .overlay(alignment: .leading) {
                    if trailerSearching {
                        ProgressView().controlSize(.small)
                            .padding(.leading, Desk.tv(16))
                            .allowsHitTesting(false)
                    }
                }
                .accessibilityLabel(LocalizedStringKey(trailerSearching ? "Recherche de la bande-annonce" : trailerTitle))
            if trailer.countdownStartedAt == nil, trailer.phase == .loading {
                ProgressView().controlSize(.small)
                    .accessibilityLabel("Chargement de l’aperçu")
            }
        }
    }

    private func crewText(_ people: [IPTVPersonCredit]) -> String {
        people.map { person in
            guard let role = TitleFacts.clean(person.role) else { return person.name }
            return "\(person.name) (\(role))"
        }.joined(separator: " · ")
    }

    private var filmCrew: some View {
        VStack(alignment: .leading, spacing: Desk.tv(6)) {
            if !titleCredits.directors.isEmpty {
                crewLine("Réalisation", people: titleCredits.directors, id: "directors")
            }
            if !titleCredits.producers.isEmpty {
                crewLine("Production", people: titleCredits.producers, id: "producers")
            }
        }
    }

    private func crewLine(_ title: String, people: [IPTVPersonCredit], id: String) -> some View {
        (Text(InterfaceLanguage.text(title) + "  ").foregroundColor(.white.opacity(0.75))
         + Text(crewText(people)).foregroundColor(.white))
            .font(Desk.font(.caption))
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityIdentifier("media-detail-\(id)")
    }

    private func castPortrait(_ person: IPTVPersonCredit, index: Int, width: CGFloat, imageHeight: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: Desk.tv(4)) {
            FilmCastPhoto(person: person, index: index)
                .id(person)
                #if os(macOS) || os(tvOS)
                .frame(width: min(width, imageHeight), height: imageHeight)
                .clipShape(Circle())
                #else
                .frame(width: width, height: imageHeight)
                .clipShape(RoundedRectangle(cornerRadius: Desk.tv(12)))
                #endif
            Text(person.name).font(Desk.font(.caption, .semibold))
                .lineLimit(2).frame(maxWidth: .infinity, alignment: .leading)
            if let role = TitleFacts.clean(person.role) {
                Text(role).font(Desk.font(.caption2)).foregroundStyle(.white.opacity(0.78))
                    .lineLimit(2).fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .frame(width: width, alignment: .topLeading)
        .accessibilityElement(children: .contain)
        .contentShape(.accessibility, Rectangle())
        .accessibilityLabel(person.name)
        .accessibilityValue(person.role ?? "")
        .accessibilityIdentifier("media-detail-cast-\(index)")
    }

    /// The case of a page of the desk, as large as the right of the page
    /// allows and in the middle of that room. The room rises from under the
    /// row of Back into it, since its keys stay on the left, from `top`, the
    /// top of the page, down to what lies under it: the distribution, the
    /// line of the keys or the seasons (David, 13/12: « la jaquette en mode
    /// detail pourquoi si basse ? centre la bien », then « sans la réduire,
    /// il fallait juste la centrer, et dans chaque vue, film serie etc, il
    /// faut bien centrer la jaquette et la monter au maximum, genre c une
    /// boite du film quoi, c important de bien la voir »).
    private func deskCase<Content: View>(top: CGFloat, @ViewBuilder _ content: () -> Content) -> some View {
        let shown = content()
        return GeometryReader { slot in
            let place = slot.frame(in: .named(Self.deskSheetSpace))
            let height = max(slot.size.height, place.maxY - top)
            shown
                .frame(width: slot.size.width, height: height)
                .position(x: slot.size.width / 2, y: slot.size.height - height / 2)
        }
    }

    private static let deskSheetSpace = "media-detail-desk-sheet"
    private static func castStripHeight(_ sheet: CGSize) -> CGFloat {
        min(Desk.tv(240), max(Desk.tv(154), sheet.height * 0.21))
    }

    private var filmMediaContent: some View {
        ZStack {
            if trailer.isPresented {
                Color.black.aspectRatio(16 / 9.0, contentMode: .fit)
                    .overlay { trailerPicture }
                    .clipShape(RoundedRectangle(cornerRadius: Desk.tv(14)))
                    .accessibilityElement(children: .contain)
                    .accessibilityIdentifier("media-detail-trailer-inline")
                    .accessibilityValue(trailer.phase.rawValue)
                    #if os(tvOS) && FLUX_CATALOG_UI_TESTING
                    .background(TVCatalogControlFrameProbe(identifier: "media-detail-trailer-inline", reportsGeometry: true).allowsHitTesting(false))
                    #endif
            } else {
                MediaDetailCaseArtwork(item: item, year: details.year ?? item.details.year, showsFormat: false)
            }
        }
    }

    private var filmMedia: some View {
        VStack(spacing: Desk.tv(12)) {
            GeometryReader { slot in
                filmMediaContent
                    .frame(width: slot.size.width, height: slot.size.height)
            }
        }
    }

    @ViewBuilder private var trailerPicture: some View {
        if trailer.phase == .failed {
            VStack(spacing: Desk.tv(20)) {
                Image(systemName: "play.slash").font(Desk.font(.largeTitle))
                Text(LocalizedStringKey(trailer.errorMessage ?? "Bande-annonce indisponible."))
                    .font(Desk.font(.title3)).multilineTextAlignment(.center)
            }.padding(Desk.tv(40))
        } else if let player = trailer.player {
            ZStack {
                TrailerVideoSurface(player: player)
                    .allowsHitTesting(false)
                    .accessibilityIdentifier("media-detail-trailer-video")
                if trailer.phase == .loading {
                    ProgressView("Chargement de la bande-annonce…").allowsHitTesting(false)
                }
            }
            .accessibilityValue(trailer.phase.rawValue)
        } else {
            #if os(tvOS)
            // While the Apple TV resolves the YouTube route on the device
            // (lot YT, 12/12), the sleeve stays black and says it is loading.
            if trailer.phase == .loading {
                ProgressView("Chargement de la bande-annonce…").allowsHitTesting(false)
            }
            #else
            if let youtube = trailer.youtube {
                let token = trailer.generation
                // The toolbar has its own row; it never covers the official player.
                YouTubeTrailerView(trailer: youtube, command: trailer.webCommand) { event in
                    trailer.receive(event, generation: token)
                }
                .accessibilityIdentifier("media-detail-trailer-video")
            }
            #endif
        }
    }
}

/// Uses the renderer's font metrics, including line spacing, so a page
/// ends before the controls rather than trusting a character-count guess.
@MainActor enum MediaDetailReading {
    private struct Key: Equatable {
        let text: String
        let width: CGFloat
        let height: CGFloat
        let navigationHeight: CGFloat
        let fontSize: CGFloat
        let lineSpacing: CGFloat
        // The size first: the text is long.
        static func == (a: Key, b: Key) -> Bool {
            a.fontSize == b.fontSize && a.width == b.width && a.height == b.height && a.navigationHeight == b.navigationHeight
                && a.lineSpacing == b.lineSpacing && a.text == b.text
        }
    }
    private static var cached: (key: Key, pages: [String])?
    /// The last sizes tried: the search of one overlay asks for up to six of
    /// them at each page that is turned.
    private static var fitsCached: [(key: Key, fits: Bool)] = []

    /// Whether the whole text holds on one screen at this size, with the
    /// renderer's own metrics: the size search of the description overlay.
    static func singlePage(_ text: String, width: CGFloat, height: CGFloat, fontSize: CGFloat, lineSpacing: CGFloat) -> Bool {
        let key = Key(text: text, width: max(fontSize * 2, width - 4), height: max(fontSize * 1.25, height - 3),
                      navigationHeight: 0, fontSize: fontSize, lineSpacing: lineSpacing)
        if let known = fitsCached.last(where: { $0.key == key }) { return known.fits }
        #if os(macOS)
        let font = NSFont.systemFont(ofSize: fontSize)
        #else
        let font = UIFont.systemFont(ofSize: fontSize)
        #endif
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineSpacing = lineSpacing
        let bounds = (text as NSString).boundingRect(
            with: CGSize(width: key.width, height: .greatestFiniteMagnitude),
            options: [.usesLineFragmentOrigin, .usesFontLeading],
            attributes: [.font: font, .paragraphStyle: paragraph], context: nil)
        let fits = ceil(bounds.height) <= key.height
        if fitsCached.count >= 8 { fitsCached.removeFirst() }
        fitsCached.append((key, fits))
        return fits
    }

    static func pages(_ text: String, width: CGFloat, height: CGFloat, navigationHeight: CGFloat,
                      fontSize: CGFloat, lineSpacing: CGFloat) -> [String] {
        let key = Key(text: text, width: max(fontSize * 2, width - 4), height: max(fontSize * 1.25, height - 3),
                      navigationHeight: navigationHeight, fontSize: fontSize, lineSpacing: lineSpacing)
        if let cached, cached.key == key { return cached.pages }
        #if os(macOS)
        let font = NSFont.systemFont(ofSize: fontSize)
        #else
        let font = UIFont.systemFont(ofSize: fontSize)
        #endif
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineSpacing = lineSpacing
        func fits(_ candidate: String, height: CGFloat) -> Bool {
            let bounds = (candidate as NSString).boundingRect(
                with: CGSize(width: key.width, height: .greatestFiniteMagnitude),
                options: [.usesLineFragmentOrigin, .usesFontLeading],
                attributes: [.font: font, .paragraphStyle: paragraph], context: nil)
            return ceil(bounds.height) <= height
        }
        let pages: [String]
        if fits(text, height: key.height) { pages = [text] }
        else {
            let height = max(fontSize * 1.25, key.height - navigationHeight)
            pages = SynopsisPages.fitting(text) { fits($0, height: height) }
        }
        cached = (key, pages)
        return pages
    }
}

/// Only this small view redraws the progress bar, not the entire film screen.
/// A line at the foot of the key of the trailer, which fills until it starts.
private struct MediaTrailerCountdown: View {
    let startedAt: Date
    /// The key under it is filled while the remote is on it.
    var onPlate = false
    @Environment(\.fluxRichMotion) private var richMotion
    var body: some View {
        // The bar fills over seconds: twenty tellings a second are smooth,
        // four already are, and with the movements off (Fluide) the main
        // thread redraws the bar five times less often (P5, mission 0.9.64).
        TimelineView(.animation(minimumInterval: richMotion ? 0.05 : 0.25)) { timeline in
            let elapsed = max(0, timeline.date.timeIntervalSince(startedAt))
            let remaining = max(0, Int(ceil(TrailerPreviewController.countdownDuration - elapsed)))
            let fraction = min(1, elapsed / TrailerPreviewController.countdownDuration)
            GeometryReader { area in
                ZStack(alignment: .leading) {
                    Capsule().fill(onPlate ? AnyShapeStyle(.selectionInk.opacity(0.28)) : AnyShapeStyle(Color.white.opacity(0.22)))
                    Capsule().fill(onPlate ? AnyShapeStyle(.selectionInk.opacity(0.85)) : AnyShapeStyle(Color.cyan)).frame(width: area.size.width * fraction)
                }
            }
            .frame(height: Desk.tv(4))
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Décompte de la bande-annonce")
            .accessibilityValue("\(remaining)")
            .accessibilityIdentifier("media-detail-trailer-countdown")
        }
    }
}

/// One lightweight sleeve uses the full cover, a printed spine and a fixed
/// perspective. It never starts a renderer, animation loop or media session.
private struct MediaDetailCaseArtwork: View {
    let item: IPTVItem
    let year: String?
    var expanded = true
    var hero: MediaDetailHero? = nil
    var showsFormat = true
    /// Room kept on the sides for the perspective and the shadow.
    var sideMargin: CGFloat = 70
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.fluxRichMotion) private var richMotion
    private var format: CasePackageFormat { .resolve(year: year) }

    var body: some View {
        GeometryReader { geometry in
            // A wide blurred shadow is drawn again with each picture of the
            // screen: an Apple TV HD in Fluide does without.
            let flat = !richMotion && FluxGraphics.device.modest
            let ratio = CGFloat(format.halfWidth / format.halfHeight)
            let height = max(1, min(geometry.size.height - (showsFormat ? 42 : 0), (geometry.size.width - sideMargin) / ratio))
            let width = height * ratio
            // Without a flight (an Apple TV), the case rests at its angle and
            // fades with its fiche: nothing of it stays once the fiche is gone.
            let resting = expanded || hero == nil
            VStack(spacing: 14) {
                MediaDetailCaseBox(item: item, format: format)
                    .rotation3DEffect(.degrees(resting ? -8 : 0), axis: (x: 0, y: 1, z: 0), perspective: 0.28)
                    .modifier(MediaDetailCaseFlourish(expanded: expanded, active: hero != nil && !reduceMotion))
                    .shadow(color: .black.opacity(flat ? 0 : 0.55), radius: flat ? 0 : 14, x: resting ? 12 : 3, y: resting ? 14 : 4)
                    .modifier(MediaDetailCaseHero(hero: hero, isSource: expanded))
                    .opacity(hero == nil && !expanded ? 0 : 1)
                    .frame(width: width, height: height)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("Boîtier \(format.title) · \(item.name)")
                    .accessibilityIdentifier("media-detail-box")
                    #if FLUX_CATALOG_UI_TESTING
                    #if os(tvOS)
                    .background(TVCatalogControlFrameProbe(identifier: "media-detail-box").allowsHitTesting(false))
                    #elseif os(macOS)
                    .background(CatalogDetailBoxFrameProbe().allowsHitTesting(false))
                    #endif
                    #endif
                if showsFormat {
                    Text(format.title)
                        .font(.system(size: max(Desk.size(12), min(Desk.pt(18), height * 0.028)), weight: .semibold))
                        .tracking(3).foregroundStyle(.white.opacity(0.55))
                        .opacity(expanded ? 1 : 0)
                }
            }
            .frame(width: geometry.size.width, height: geometry.size.height)
        }
        .allowsHitTesting(false)
    }
}

/// The case fills the frame it is given, so that it can start at the size of
/// the sleeve it comes from.
private struct MediaDetailCaseBox: View {
    let item: IPTVItem
    let format: CasePackageFormat

    var body: some View {
        GeometryReader { geometry in
            let width = geometry.size.width, height = geometry.size.height
            let spine = max(6, width * (format == .vhs ? 0.115 : 0.075))
            let radius = max(3, width * 0.018)
            let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
            HStack(spacing: 0) {
                LinearGradient(colors: [.black, Color(white: 0.20), Color(white: 0.075)],
                               startPoint: .leading, endPoint: .trailing)
                    .frame(width: spine, height: height)
                    .overlay {
                        Text(item.name)
                            .font(.system(size: max(6, height * 0.026), weight: .semibold))
                            .foregroundStyle(.white.opacity(0.84))
                            .lineLimit(1).minimumScaleFactor(0.65)
                            .frame(width: height * 0.78, height: spine)
                            .rotationEffect(.degrees(-90))
                            .frame(width: spine, height: height)
                    }
                    .overlay(alignment: .trailing) { Rectangle().fill(.white.opacity(0.26)).frame(width: 1) }
                ArtworkView(url: item.logoURL, fit: true) {
                    VStack(spacing: 18) {
                        Image(systemName: item.isSeriesCollection ? "square.stack.3d.up" : "film")
                            .font(.system(size: max(12, height * 0.09), weight: .light))
                        Text(item.name).font(.system(size: max(10, height * 0.045), weight: .bold))
                            .multilineTextAlignment(.center).lineLimit(5)
                    }
                    .foregroundStyle(.white.opacity(0.86)).padding(max(4, width * 0.07))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(LinearGradient(colors: [Color(red: 0.09, green: 0.16, blue: 0.21), .black], startPoint: .topLeading, endPoint: .bottomTrailing))
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(.black)
                .clipShape(RoundedRectangle(cornerRadius: max(2, radius * 0.55)))
                .padding(.vertical, format == .vhs ? 4 : 6)
                .padding(.trailing, format == .vhs ? 4 : 6)
            }
            .frame(width: width, height: height)
            .background(Color(white: 0.08), in: shape)
            .clipShape(shape)
            .overlay {
                LinearGradient(stops: [.init(color: .white.opacity(0.16), location: 0),
                                       .init(color: .clear, location: 0.16),
                                       .init(color: .clear, location: 0.82),
                                       .init(color: .white.opacity(0.045), location: 1)],
                               startPoint: .topLeading, endPoint: .bottomTrailing)
                    .clipShape(shape)
            }
            .overlay { shape.strokeBorder(.white.opacity(0.40), lineWidth: 1.2) }
        }
    }
}

private struct MediaDetailCaseHero: ViewModifier {
    let hero: MediaDetailHero?
    let isSource: Bool
    @ViewBuilder func body(content: Content) -> some View {
        if let hero { content.matchedGeometryEffect(id: hero.id, in: hero.namespace, properties: .frame, anchor: .center, isSource: isSource) }
        else { content }
    }
}

/// While the case travels between the shelf and the fiche it turns further
/// than its resting angle, the way a hand turns a sleeve to read its front.
private struct MediaDetailCaseFlourish: ViewModifier {
    let expanded: Bool
    let active: Bool
    @ViewBuilder func body(content: Content) -> some View {
        if active {
            content.keyframeAnimator(initialValue: 0.0, trigger: expanded) { view, turn in
                view.rotation3DEffect(.degrees(turn), axis: (x: 0.14, y: 1, z: 0), perspective: 0.42)
            } keyframes: { _ in
                KeyframeTrack {
                    CubicKeyframe(expanded ? -30.0 : 20.0, duration: 0.18)
                    SpringKeyframe(0.0, duration: 0.5, spring: .bouncy)
                }
            }
        } else { content }
    }
}

#if !os(tvOS)
private struct MediaDetailMetrics {
    let wide: Bool
    let horizontalPadding: CGFloat
    let verticalPadding: CGFloat
    let gap: CGFloat
    let informationGap: CGFloat
    let headerHeight: CGFloat
    let hintHeight: CGFloat
    let informationWidth: CGFloat
    let mainHeight: CGFloat
    let caseHeight: CGFloat
    let episodeHeight: CGFloat
    let episodeWidth: CGFloat
    let episodeCardHeight: CGFloat
    let episodeThumbnailHeight: CGFloat
    let episodeLabelSize: CGFloat
    let titleSize: CGFloat
    let bodySize: CGFloat
    let metadataSize: CGFloat
    let titleLines: Int
    let metadataLines: Int
    let synopsisLines: Int

    init(size: CGSize, series: Bool, safeAreaInsets: EdgeInsets) {
        wide = size.width >= 920 && size.height >= 680
        horizontalPadding = wide ? max(16, min(36, size.width * 0.018)) : (series ? 20 : 10)
        verticalPadding = wide ? max(28, min(56, size.width * 0.028)) : 20
        headerHeight = 54
        hintHeight = 18
        titleSize = wide ? min(48, max(34, size.width * 0.026)) : 32
        bodySize = wide ? min(27, max(20, size.width * 0.014)) : 19
        metadataSize = wide ? min(21, max(15, size.width * 0.011)) : 15
        titleLines = 3
        metadataLines = 2
        informationGap = 18
        gap = wide ? 22 : 18
        let usableWidth = max(1, size.width - horizontalPadding * 2)
        informationWidth = usableWidth * 0.4
        episodeHeight = series ? max(190, min(240, size.height * 0.235)) : 0
        episodeWidth = wide ? max(250, min(330, usableWidth * 0.225)) : 270
        episodeCardHeight = max(142, episodeHeight - 48)
        episodeLabelSize = metadataSize
        episodeThumbnailHeight = min(82, max(58, episodeCardHeight * 0.42))
        let available = size.height - verticalPadding * 2 - headerHeight - hintHeight - gap * (series ? 3 : 2) - episodeHeight
        mainHeight = max(280, available)
        caseHeight = wide ? mainHeight : min(560, max(320, usableWidth * 1.2))
        // Reserve title, metadata and controls before fitting the synopsis.
        let summaryBudget = mainHeight - titleSize * 1.25 * CGFloat(titleLines) - metadataSize * 1.3 * CGFloat(metadataLines) - headerHeight - informationGap * 4
        let fittingLines = max(2, Int((summaryBudget + 6) / (bodySize * 1.25 + 6)))
        synopsisLines = wide ? min(series ? 5 : 9, fittingLines) : 7
    }
}
#endif

private struct MediaDetailControlStyle: ButtonStyle {
    let highlighted: Bool
    var primary = false
    var compact = false
    /// The key of the favourites: its title changes with the lists.
    var roomy = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.fluxRichMotion) private var richMotion
    @Environment(\.isEnabled) private var isEnabled
    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: Desk.tv(16), style: .continuous)
        let lit = highlighted && isEnabled
        // One key alone is filled, the selected one. The main key was white
        // whether it was selected or not, next to a yellow one: "on confond
        // avec ce qui est selectionné" (David, 3/12).
        let ink = FluxSelection.ink(lit, otherwise: Color.white.opacity(isEnabled ? 1 : 0.5))
        let fill = FluxSelection.fill(lit, otherwise: primary ? Color.white.opacity(0.24) : Color.black.opacity(0.33))
        configuration.label
            .minimumScaleFactor(roomy ? 0.8 : 1)
            // The keys of a television, at the size of the window of a Mac.
            .font(.system(size: Desk.tv(22), weight: primary ? .bold : .semibold))
            .padding(.horizontal, Desk.tv(compact ? 8 : 18)).padding(.vertical, Desk.tv(12))
            .frame(minWidth: roomy ? Desk.tv(150) : compact ? Desk.tv(48) : nil, minHeight: Desk.tv(66))
            #if os(macOS)
            .frame(minWidth: primary || roomy ? 100 : nil, minHeight: primary || roomy ? 44 : nil)
            #endif
            .foregroundStyle(ink)
            .background(fill, in: shape)
            .fluxWindow(radius: Desk.tv(16))
            .overlay(shape.strokeBorder(FluxSelection.frame(lit, otherwise: Color.white.opacity(primary ? 0.45 : 0.2)),
                                        lineWidth: lit ? FluxSelection.line : primary ? 2 : 1))
            #if os(macOS) || os(tvOS)
            .overlay {
                // A dark line keeps the frame apart from the picture behind.
                if lit { shape.inset(by: -Desk.tv(2)).stroke(.black.opacity(0.7), lineWidth: Desk.tv(2)).allowsHitTesting(false) }
            }
            #endif
            .opacity(configuration.isPressed ? 0.82 : 1)
            .contentShape(RoundedRectangle(cornerRadius: Desk.tv(16)))
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
            .animation(reduceMotion || !richMotion ? nil : .easeOut(duration: 0.16), value: highlighted)
            .animation(reduceMotion || !richMotion ? nil : .easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

private struct MediaDetailEpisodeStyle: ButtonStyle {
    let highlighted: Bool
    /// Scale of the episode under the pointer or the focus.
    var lift: CGFloat = 1.016
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.fluxRichMotion) private var richMotion
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.985 : highlighted && !reduceMotion ? lift : 1)
            .opacity(configuration.isPressed ? 0.85 : 1)
            .animation(reduceMotion || !richMotion ? nil : .easeOut(duration: 0.16), value: highlighted)
            .animation(reduceMotion || !richMotion ? nil : .easeOut(duration: 0.12), value: configuration.isPressed)
            .fluxFocusLift(highlighted, in: RoundedRectangle(cornerRadius: Desk.tv(16)), grow: 1, angle: 1.5)
    }
}

#if os(macOS) || os(tvOS)
// MARK: - Desk fiche (Mac and Apple TV): a glass sheet over the blurred catalogue

extension MediaDetailPresentation {
    private var sectionTint: Color {
        if item.isSeriesCollection { return EpisodeFacts.tint }
        return item.kind == .live ? .cyan : Color(red: 1, green: 0.76, blue: 0.49)
    }
    private var sectionTitle: String { item.isSeriesCollection ? "SÉRIE" : item.kind == .live ? "EN DIRECT" : "CINÉMA" }
    private var sectionSymbol: String { item.isSeriesCollection ? "square.stack.3d.up.fill" : item.kind == .live ? "tv.fill" : "film.fill" }
    private var caseYear: String? { details.year ?? item.details.year }
    private static var television: Bool {
        #if os(tvOS)
        true
        #else
        false
        #endif
    }

    func deskLayout(_ size: CGSize) -> some View {
        Group {
            if item.isSeriesCollection { seriesSheet(size) } else { filmSheet(size) }
        }
        .frame(width: size.width, height: size.height)
    }

    private var kindBadge: some View {
        Label {
            Text(LocalizedStringKey(sectionTitle)).tracking(1.3)
        } icon: {
            Image(systemName: sectionSymbol).foregroundStyle(sectionTint)
        }
        .font(Desk.system(12, .semibold))
        .foregroundStyle(.white.opacity(0.88))
    }

    private func clean(_ value: String?) -> String? { TitleFacts.clean(value) }
    /// A full date or a year becomes the year alone.
    private func yearText(_ value: String?) -> String? { TitleFacts.year(value) }
    /// "01:48:00", "108" and "108 min" all read as "1 h 48".
    private func durationText(_ value: String?) -> String? { TitleFacts.duration(value) }
    private func ratingText(_ value: String?) -> String? { TitleFacts.rating(value) }
    /// Each genre once: the chips are told apart by their name, and a
    /// provider may give the same genre twice.
    private var genres: [String] { TitleFacts.genres(details.genre) }

    /// The day the title came out, in the words of the interface, when its
    /// provider writes a full date; its year otherwise.
    private var releaseText: String? {
        let code = InterfaceLanguage.current
        return PrintedDays.text(info?.released, language: code) ?? yearText(details.year)
    }
    /// What the provider says of the picture and the sound of the stream
    /// ("4K", "Dolby Vision", "5.1"): outlined, apart from the facts of the title.
    private func technicalChip(_ text: String) -> some View {
        // The size of a chip of the title, so that both stand on one line.
        Text(verbatim: text).font(Desk.system(13, .semibold)).lineLimit(1)
            .padding(.horizontal, Desk.pt(11)).padding(.vertical, Desk.pt(6))
            .foregroundStyle(.white.opacity(0.88))
            .overlay(Capsule().strokeBorder(.white.opacity(0.36), lineWidth: 1))
            .accessibilityIdentifier("media-detail-technical")
    }

    private func chip(_ text: String, symbol: String? = nil, tint: Color = .white) -> some View {
        HStack(spacing: Desk.pt(5)) {
            if let symbol { Image(systemName: symbol).font(Desk.system(11, .bold)).foregroundStyle(tint) }
            Text(text).font(Desk.system(13, .semibold)).lineLimit(1)
        }
        .padding(.horizontal, Desk.pt(11)).padding(.vertical, Desk.pt(6))
        .foregroundStyle(.white.opacity(0.91))
        .background(.white.opacity(0.09), in: Capsule())
    }

    private var chips: some View {
        DeskFlow(spacing: Desk.pt(8)) {
            if let day = releaseText { chip(day, symbol: "calendar") }
            if let duration = durationText(details.duration) { chip(duration, symbol: "clock") }
            if let rating = ratingText(details.rating) { chip(rating, symbol: "star.fill", tint: .yellow) }
            if let country = shownCountry { chip(country, symbol: "globe") }
            ForEach(shownTechnical, id: \.self) { technicalChip($0) }
            ForEach(genres, id: \.self) { genre in chip(genre) }
        }
    }

    private func progressNote(for id: String) -> some View {
        let entry = playback.history.entries[id]
        return Group {
            if let entry, entry.completed || entry.resumable {
                HStack(spacing: Desk.pt(10)) {
                    ProgressView(value: entry.fraction).tint(sectionTint).frame(maxWidth: Desk.pt(220))
                    Text(entry.resumable ? "À reprendre · \(Int((entry.fraction * 100).rounded())) %" : "✓ Vu")
                        .font(Desk.font(.caption, .medium)).foregroundStyle(.white.opacity(0.7))
                }
            }
        }
    }

    // MARK: Film

    private func filmSheet(_ sheet: CGSize) -> some View {
        let padding = Desk.tv(6)
        let gap = Desk.tv(8)
        let columnWidth = max(1, sheet.width - 2 * padding - gap)
        let mediaWidth = min(columnWidth * 0.63, max(columnWidth * 0.50, columnWidth - Desk.tv(570)))
        let margin = Desk.tv(14)
        return VStack(alignment: .leading, spacing: Desk.tv(12)) {
            HStack(spacing: Desk.tv(20)) {
                control("back", title: "Retour au catalogue", icon: "chevron.left", action: dismiss)
                kindBadge
                Spacer(minLength: Desk.tv(12))
            }
            .deskFocusSection()
            HStack(alignment: .top, spacing: gap) {
                filmInformation
                deskCase(top: margin) { filmMediaContent }.frame(width: mediaWidth)
            }
            .frame(maxHeight: .infinity)
            if !titleCredits.cast.isEmpty {
                filmCastStrip.frame(height: Self.castStripHeight(sheet))
            }
            controlsHint
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .padding(.horizontal, padding)
        .padding(.vertical, margin)
        .frame(width: sheet.width, height: sheet.height)
        .coordinateSpace(name: Self.deskSheetSpace)
        .background(fullScreenBackdrop)
        .opacity(expanded ? 1 : Self.television ? 0.02 : 0)
        .accessibilityElement(children: .contain)
        // The page occupies the whole sheet. The accessibility container
        // must keep those bounds even where its content leaves empty room.
        .contentShape(.accessibility, Rectangle())
        .accessibilityIdentifier("media-detail-fullscreen")
        #if FLUX_CATALOG_UI_TESTING
        #if os(tvOS)
        .background(TVCatalogControlFrameProbe(identifier: "media-detail-fullscreen", reportsGeometry: true).allowsHitTesting(false))
        #elseif os(macOS)
        .background(CatalogDetailControlFrameProbe(identifier: "media-detail-fullscreen").allowsHitTesting(false))
        #endif
        #endif
    }

    private var fullScreenBackdrop: some View {
        GeometryReader { geometry in
            ZStack {
                Color(red: 0.025, green: 0.035, blue: 0.055)
                ArtworkView(url: item.backdropURL ?? item.logoURL, fit: false) { Color.clear }
                    .frame(width: geometry.size.width, height: geometry.size.height)
                    .clipped()
                readingScrim
            }
        }.ignoresSafeArea().allowsHitTesting(false).accessibilityHidden(true)
    }

    private var readingScrim: some View {
        ZStack {
            LinearGradient(stops: [
                .init(color: .black.opacity(0.86), location: 0),
                .init(color: .black.opacity(0.73), location: 0.38),
                .init(color: .black.opacity(0.22), location: 0.72),
                .init(color: .black.opacity(0.12), location: 1)
            ], startPoint: .leading, endPoint: .trailing)
            LinearGradient(colors: [.clear, .black.opacity(0.48)], startPoint: .center, endPoint: .bottom)
        }
        .allowsHitTesting(false).accessibilityHidden(true)
    }

    private var filmInformation: some View {
        VStack(alignment: .leading, spacing: Desk.tv(8)) {
            Text(item.name)
                .font(.system(size: Desk.tv(53), weight: .bold)).tracking(-0.7)
                .lineLimit(1).minimumScaleFactor(0.6)
                .accessibilityAddTraits(.isHeader)
                .accessibilityIdentifier("media-detail-title")
            chips
            HStack(spacing: Desk.tv(12)) {
                playbackControl
                control("favorite", title: isFavorite ? InterfaceLanguage.text("Dans les favoris") : InterfaceLanguage.text("Favoris"),
                        icon: isFavorite ? "star.fill" : "star", action: askFavorites)
                control("description", title: "Description complète", icon: "text.alignleft", iconOnly: true) {
                    descriptionChunk = 0; expandedDescription = true; setFocus("description-back")
                }
                trailerControlWithStatus
                personalControl
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .deskFocusSection()
            progressNote(for: library.historyID(for: item))
            Divider().overlay(.white.opacity(0.18))
            filmSynopsisReader.frame(minHeight: Desk.tv(150), maxHeight: .infinity).layoutPriority(1)
            filmCrew
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    /// The start of the story that fits its place, ended by "…" when it is
    /// cut: the whole of it stays one key away, in "Description complète".
    private var filmSynopsisReader: some View {
        GeometryReader { geometry in
            let fontSize = Desk.tv(24)
            let gap = Desk.tv(7)
            let titleHeight = Desk.tv(23)
            let room = max(fontSize * 1.25, geometry.size.height - titleHeight - gap * 2)
            let lines = max(1, Int(room / (fontSize * 1.25 + Desk.tv(5))))
            VStack(alignment: .leading, spacing: gap) {
                Text("SYNOPSIS").font(Desk.font(.caption, .bold)).tracking(1.3)
                    .foregroundStyle(.white.opacity(0.82)).frame(height: titleHeight, alignment: .leading)
                Text(synopsis)
                    .font(.system(size: fontSize)).lineSpacing(Desk.tv(5))
                    .foregroundStyle(.white.opacity(0.94))
                    .lineLimit(lines).truncationMode(.tail)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityLabel("Synopsis")
                    .accessibilityValue(synopsis)
                    .accessibilityIdentifier("media-detail-synopsis")
                Spacer(minLength: 0)
            }
            #if os(tvOS) && FLUX_CATALOG_UI_TESTING
            .background(TVCatalogSynopsisProbe(identifier: "media-detail-synopsis", text: synopsis,
                                               page: 0, count: 1).allowsHitTesting(false))
            #endif
        }
    }

    private var filmCastStrip: some View {
        GeometryReader { geometry in
            let all = titleCredits.cast
            let gap = Desk.tv(18)
            let cardWidth = Desk.tv(148)
            let capacity = max(1, Int((geometry.size.width - Desk.tv(96) - gap * 2) / (cardWidth + gap)))
            let count = max(1, (all.count + capacity - 1) / capacity)
            let current = max(0, min(castPage, count - 1))
            let first = current * capacity
            let indices = Array(first..<min(first + capacity, all.count))
            VStack(alignment: .leading, spacing: Desk.tv(8)) {
                Text("DISTRIBUTION").font(Desk.font(.caption, .bold)).tracking(1.3)
                    .foregroundStyle(.white.opacity(0.82)).accessibilityAddTraits(.isHeader)
                HStack(alignment: .center, spacing: gap) {
                    if count > 1 {
                        control("cast-previous", title: "Acteurs précédents", icon: "chevron.left", iconOnly: true) { moveCast(-1) }
                            .disabled(current == 0)
                    }
                    ForEach(indices, id: \.self) { index in
                        // Keep two name and two role lines inside the existing
                        // strip. The portrait gives this extra line its room.
                        castPortrait(all[index], index: index, width: cardWidth,
                                     imageHeight: max(Desk.tv(28), geometry.size.height - Desk.tv(132)))
                    }
                    Spacer(minLength: 0)
                    if count > 1 {
                        control("cast-next", title: "Acteurs suivants", icon: "chevron.right", iconOnly: true) { moveCast(1) }
                            .disabled(current + 1 >= count)
                    }
                }
                .deskFocusSection()
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("media-detail-cast")
            .onChange(of: count, initial: true) { _, value in
                castPageCount = value
                castPage = min(castPage, value - 1)
                if value == 1, focusedID.hasPrefix("cast-") { setFocus(openingFocus) }
                else if value > 1, focusedID == "cast-next", castPage + 1 >= value { setFocus("cast-previous") }
                else if value > 1, focusedID == "cast-previous", castPage == 0 { setFocus("cast-next") }
            }
        }
    }

    // MARK: Series: the sheet of a film, the seasons in tabs, the episodes in a rail
    //
    // "la colonne de droite avec aperçu on se sert que du haut en fait, on
    // peut pas revoir cette interface series ?", "go A alors on va voir",
    // then, on a first drawing: "pochette petite sur ta capture améliore
    // cette interface c pas terrible là, faut que ça soit pratique aussi a
    // gerer a la telecommande" (David, 2/12). The sheet of a series is the
    // sheet of a film: its title, its facts and its actions on the left, its
    // sleeve on the right, as tall as the room allows. Under them the seasons
    // stand in a line of tabs, and the episodes of the season in a rail: each
    // with its picture, its name, its length and what was watched of it.
    //
    // With a remote: the sheet opens on the episode to go on with, and OK
    // plays it; Play/Pause plays it from anywhere. Down goes to the seasons,
    // on the one in use, then to the episodes, on the one selected; Left and
    // Right move along a line, and moving along the seasons shows the
    // episodes of each at once. OK on a season enters its episodes.

    /// Width of an episode of the rail: five stand across a television, and
    /// the next one shows that the rail goes on.
    private static var episodeCardWidth: CGFloat { EpisodeFacts.width }
    /// Room that a line of tabs or of episodes keeps above and below what it
    /// holds, for the ring and the lift of the one under the remote.
    private static var lineInset: CGFloat { EpisodeFacts.inset }
    /// From the first title of a line to the edge of the screen. A line goes
    /// on to that edge, as the shelves of a television do: what was passed
    /// leaves by the side, and what follows shows that the line goes on.
    private static var lineBleed: CGFloat { EpisodeFacts.bleed }

    private func seriesSheet(_ sheet: CGSize) -> some View {
        let padding = Desk.tv(6)
        let rail = Self.episodeCardWidth * 9 / 16 + Desk.tv(70) + 2 * Self.lineInset
        let tabs = Desk.tv(46) + 2 * Self.lineInset
        let margin = Desk.tv(20)
        return VStack(alignment: .leading, spacing: Desk.tv(18)) {
            HStack(spacing: Desk.tv(20)) {
                control("back", title: "Retour au catalogue", icon: "chevron.left", action: dismiss)
                kindBadge
                Spacer(minLength: Desk.tv(12))
            }
            .deskFocusSection()
            HStack(alignment: .top, spacing: Desk.tv(26)) {
                seriesInformation
                    .frame(maxWidth: Desk.tv(900), maxHeight: .infinity, alignment: .topLeading)
                // The trailer of the series plays where its case stands, as a film's does.
                deskCase(top: margin) {
                    if trailer.isPresented {
                        Color.black.aspectRatio(16 / 9.0, contentMode: .fit)
                            .overlay { trailerPicture }
                            .clipShape(RoundedRectangle(cornerRadius: Desk.tv(14)))
                            .accessibilityElement(children: .contain)
                            .accessibilityIdentifier("media-detail-trailer-inline")
                            .accessibilityValue(trailer.phase.rawValue)
                    } else {
                        MediaDetailCaseArtwork(item: item, year: caseYear, expanded: expanded, hero: hero, showsFormat: false, sideMargin: 0)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .frame(maxHeight: .infinity)
            // One part for the remote, whichever tab it comes up from.
            .deskFocusSection()
            VStack(alignment: .leading, spacing: 0) {
                seasonTabs.frame(height: tabs).deskFocusSection()
                episodeRail.frame(height: rail).deskFocusSection()
            }
            // The lines go to the edges of the screen, and keep their own room below.
            .padding(.horizontal, -Self.lineBleed).padding(.bottom, -Self.lineInset)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .padding(.horizontal, padding)
        .padding(.vertical, margin)
        .frame(width: sheet.width, height: sheet.height, alignment: .topLeading)
        .coordinateSpace(name: Self.deskSheetSpace)
        .background(readingScrim.ignoresSafeArea())
        #if FLUX_CATALOG_UI_TESTING && os(macOS)
        .background(CatalogDetailControlFrameProbe(identifier: "media-detail-fullscreen").allowsHitTesting(false))
        #endif
    }

    /// The series, what can be done with the selected episode, then that
    /// episode: where it stands, its name and its story.
    private var seriesInformation: some View {
        VStack(alignment: .leading, spacing: Desk.tv(10)) {
            Text(item.name)
                .font(.system(size: Desk.tv(53), weight: .bold)).tracking(-0.7)
                .lineLimit(1).minimumScaleFactor(0.6)
                .accessibilityAddTraits(.isHeader)
            seriesChips
            HStack(spacing: Desk.tv(12)) {
                playbackControl
                control("favorite", title: isFavorite ? InterfaceLanguage.text("Dans les favoris") : InterfaceLanguage.text("Favoris"), icon: isFavorite ? "star.fill" : "star", action: askFavorites)
                watchedControl
                control("description", title: "Description complète", icon: "text.alignleft", iconOnly: true) {
                    descriptionChunk = 0; expandedDescription = true; setFocus("description-back")
                }
                // The key of the trailer of a series is there only when one is known: most series
                // have none, above all on an Apple TV, which plays no YouTube (10/12).
                if hasTrailer { trailerControlWithStatus }
                personalControl
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let episode = selectedEpisode {
                progressNote(for: episode.id)
                Divider().overlay(.white.opacity(0.18))
                Text(seriesEpisodeLabel(episode))
                    .font(Desk.font(.caption, .bold)).tracking(1.3).textCase(.uppercase)
                    .foregroundStyle(.white.opacity(0.82)).lineLimit(1)
                    .accessibilityAddTraits(.isHeader)
                if episodeIsNamed(episode) {
                    Text(episodeOwnName(episode))
                        .font(.system(size: Desk.tv(30), weight: .semibold))
                        .lineLimit(1).minimumScaleFactor(0.75)
                }
                // As many lines as the room leaves, and no more than six: the
                // text is cut where the sheet ends, without anything being
                // measured, and the whole of it is one key away.
                Text(clean(episode.details.synopsis) ?? synopsis)
                    .font(.system(size: Desk.tv(24))).lineSpacing(Desk.tv(5))
                    .foregroundStyle(.white.opacity(0.94))
                    .lineLimit(6)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                Text(seasonLoading ? "Chargement…" : "Choisissez un épisode.").font(Desk.font(.title3)).foregroundStyle(.secondary)
            }
        }
    }

    /// What is known of the series, and how long the selected episode is.
    private var seriesChips: some View {
        DeskFlow(spacing: Desk.pt(8)) {
            if let day = releaseText { chip(day, symbol: "calendar") }
            if let duration = durationText(selectedEpisode?.details.duration ?? details.duration) { chip(duration, symbol: "clock") }
            if let rating = ratingText(selectedEpisode?.details.rating ?? details.rating) { chip(rating, symbol: "star.fill", tint: .yellow) }
            if let country = shownCountry { chip(country, symbol: "globe") }
            ForEach(shownTechnical, id: \.self) { technicalChip($0) }
            ForEach(genres.prefix(3), id: \.self) { genre in chip(genre) }
        }
    }

    /// The name of an episode without the "E4 · " that the list puts in
    /// front of it: the sheet writes its number next to it already.
    private func episodeOwnName(_ episode: IPTVItem) -> String {
        EpisodeFacts.ownName(episode, number: episodeNumber(episode))
    }

    /// An episode whose name only repeats its number has no name to show.
    private func episodeIsNamed(_ episode: IPTVItem) -> Bool {
        EpisodeFacts.isNamed(episode, number: episodeNumber(episode))
    }

    /// "Saison 2 · Épisode 4", written in capitals above the name of the episode.
    private func seriesEpisodeLabel(_ episode: IPTVItem) -> String {
        namedSeason(selectedSeason) + " · " + InterfaceLanguage.format("Épisode %lld", episodeNumber(episode))
    }

    // A move changes the focus, not the counts on all the season tabs.
    private final class SeasonProgress {
        private weak var owner: PlaybackController?
        private var revision = 0
        private var previous: [IPTVSeason] = []
        private var watched: [Int: Int] = [:]

        @MainActor func counts(for seasons: [IPTVSeason], playback: PlaybackController) -> [Int: Int] {
            if owner === playback, revision == playback.historyRevision, previous == seasons { return watched }
            let history = playback.history
            owner = playback; revision = playback.historyRevision; previous = seasons
            watched = [:]
            for season in seasons {
                var count = 0
                for episode in season.episodes where history.entries[episode.id]?.completed == true { count += 1 }
                watched[season.number] = count
            }
            return watched
        }
    }

    /// The seasons, in a line: the one in use is tinted, and moving along
    /// the line shows the episodes of each at once.
    private var seasonTabs: some View {
        let watched = progress.counts(for: seasons, playback: playback)
        let selected = selectedSeason?.number
        return ScrollViewReader { reader in
            ScrollView(.horizontal) {
                HStack(spacing: Desk.tv(10)) {
                    ForEach(seasons) { season in
                        seasonTab(season, selected: season.number == selected, seen: watched[season.number] ?? 0)
                    }
                }
                .padding(.horizontal, Self.lineBleed).padding(.vertical, Self.lineInset)
            }
            #if os(macOS)
            .scrollIndicators(.never)
            #endif
            .onAppear { if let number = selectedSeason?.number { reader.scrollTo("season:\(number)", anchor: .center) } }
            .onChange(of: selectedSeason?.number) { _, number in
                guard let number else { return }
                withAnimation(reduceMotion ? nil : .easeOut(duration: 0.18)) { reader.scrollTo("season:\(number)", anchor: .center) }
            }
        }
    }

    private func seasonTab(_ season: IPTVSeason, selected: Bool, seen: Int) -> some View {
        let id = "season:\(season.number)"
        let focused = focusedID == id
        let shape = Capsule()
        // How much of the season was watched: a tick when all of it was.
        let whole = !season.episodes.isEmpty && seen == season.episodes.count
        return Button { enterSeason(season.number) } label: {
            HStack(spacing: Desk.tv(10)) {
                seasonCover(season)
                Text(seasonTitle(season)).font(.system(size: Desk.tv(24), weight: selected || focused ? .semibold : .medium)).lineLimit(1)
                if whole {
                    Image(systemName: "checkmark.circle.fill").font(.system(size: Desk.tv(20), weight: .bold))
                        .foregroundStyle(FluxSelection.ink(focused, otherwise: sectionTint))
                } else if !season.episodes.isEmpty {
                    // The number of its episodes, as a count and not as a part of its name.
                    Text(seen > 0 ? "\(seen)/\(season.episodes.count)" : "\(season.episodes.count)")
                        .font(.system(size: Desk.tv(18), weight: .semibold).monospacedDigit())
                        .padding(.horizontal, Desk.tv(9)).frame(height: Desk.tv(26))
                        .background(focused ? AnyShapeStyle(.selectionInk.opacity(0.16)) : AnyShapeStyle(Color.white.opacity(0.12)), in: Capsule())
                        .foregroundStyle(FluxSelection.ink(focused, otherwise: Color.white.opacity(0.78)))
                }
            }
            .padding(.leading, Desk.tv(20)).padding(.trailing, Desk.tv(season.episodes.isEmpty ? 20 : 12))
            .frame(height: Desk.tv(46))
            .foregroundStyle(FluxSelection.ink(focused, otherwise: Color.white.opacity(selected ? 1 : 0.86)))
            .background(FluxSelection.fill(focused, otherwise: selected ? sectionTint.opacity(0.30) : Color.white.opacity(0.08)), in: shape)
            .overlay(shape.strokeBorder(selected && !focused ? sectionTint.opacity(0.75) : .clear, lineWidth: Desk.tv(2)).allowsHitTesting(false))
            #if os(tvOS)
            .background(focusReport(id))
            #endif
            .contentShape(shape)
        }
        // The highlight of tvOS grows a control over its neighbours: a tab
        // lights itself, and stays where it stands.
        .buttonStyle(FluxBareButtonStyle())
        #if os(macOS)
        .focusable()
        #endif
        .focused($nativeFocus, equals: id)
        .focusEffectDisabled()
        #if os(tvOS)
        .fluxPointerTarget(id, $nativeFocus, quiet: true)
        #endif
        .id(id)
        .accessibilityIdentifier("media-detail-season-\(season.number)")
        .accessibilityLabel("\(seasonTitle(season)), \(season.episodes.count) épisodes")
        .accessibilityValue(selected ? "Sélectionnée" : "")
        #if os(macOS)
        .onHover { inside in if inside { focusedID = id } }
        #endif
    }

    /// The season's own picture, when the provider gives one (lot D, mission
    /// 0.9.64 — « ce que le fournisseur donne, côté Apple »): the shelf of
    /// the seasons shows it at the head of its tab. The jacket that flies to
    /// the fiche keeps the series' own picture — the case never takes a
    /// season's, so no jacket changes image during its flight.
    @ViewBuilder
    private func seasonCover(_ season: IPTVSeason) -> some View {
        if let cover = season.coverURL {
            ArtworkView(url: cover, fit: false) {
                RoundedRectangle(cornerRadius: Desk.tv(5), style: .continuous).fill(sectionTint.opacity(0.30))
            }
            .frame(width: Desk.tv(23), height: Desk.tv(34))
            .clipShape(RoundedRectangle(cornerRadius: Desk.tv(5), style: .continuous))
        }
    }

    func chooseSeason(_ number: Int) {
        guard number != selectedSeason?.number, seasons.contains(where: { $0.number == number }) else { return }
        seasonChanged(number)
    }

    /// OK on a season: its episodes, on the one that is selected there.
    private func enterSeason(_ number: Int) {
        chooseSeason(number)
        guard let season = seasons.first(where: { $0.number == number }), !season.episodes.isEmpty else { setFocus("season:\(number)"); return }
        let id = season.episodes.first(where: { $0.id == selectedEpisodeID })?.id
            ?? playback.history.episodeToResume(among: season.episodes.map(\.id))
            ?? season.episodes[0].id
        selectedEpisodeID = id
        keyboardSelection = true
        setFocus("episode:\(id)")
        #if os(tvOS)
        claimFocus()
        #endif
    }

    /// The episodes of the season in use, from left to right.
    private var episodeRail: some View {
        Group {
            if seasonLoading {
                HStack(spacing: 12) { ProgressView(); Text("Chargement des épisodes…") }.font(Desk.font(.headline))
                    .padding(.horizontal, Self.lineBleed).padding(.vertical, Self.lineInset)
            } else if seasonFailed {
                control("retry-episodes", title: "Réessayer les épisodes", icon: "arrow.clockwise") { seasonReload = UUID() }
                    .padding(.horizontal, Self.lineBleed).padding(.vertical, Self.lineInset)
            } else if episodes.isEmpty {
                Text("Aucun épisode fourni pour cette saison.").font(Desk.font(.body)).foregroundStyle(.secondary)
                    .padding(.horizontal, Self.lineBleed).padding(.vertical, Self.lineInset)
            } else {
                let selected = selectedEpisode?.id
                ScrollViewReader { reader in
                    ScrollView(.horizontal) {
                        LazyHStack(alignment: .top, spacing: Desk.tv(18)) {
                            ForEach(episodes) { episode in episodeCard(episode, selected: episode.id == selected) }
                        }
                        .padding(.horizontal, Self.lineBleed).padding(.vertical, Self.lineInset)
                    }
                    #if os(macOS)
                    .scrollIndicators(.never)
                    #endif
                    // A lazy rail knows a card that is not built yet by the
                    // identity of its episode, not by the name given to its view.
                    .onAppear { if let id = selectedEpisode?.id { reader.scrollTo(id, anchor: .center) } }
                    #if os(tvOS)
                    // The focus engine places the rail when the sheet opens:
                    // bring the selected episode into view once it has settled.
                    .task(id: selectedSeason?.number) {
                        try? await Task.sleep(nanoseconds: 150_000_000)
                        guard !Task.isCancelled, let id = selectedEpisode?.id else { return }
                        reader.scrollTo(id, anchor: .center)
                    }
                    #endif
                    // The card that takes the place of another one may stand far from it, and
                    // is not built until the rail comes to it.
                    .onChange(of: railAsked) { _, _ in
                        if let id = selectedEpisode?.id { reader.scrollTo(id, anchor: .center) }
                    }
                    .onChange(of: selectedSeason?.number) { _, _ in
                        if let id = selectedEpisode?.id { reader.scrollTo(id, anchor: .center) }
                    }
                    #if os(macOS)
                    .task(id: selectedEpisodeID) {
                        await Task.yield()
                        guard !Task.isCancelled, keyboardSelection, let id = selectedEpisodeID else { return }
                        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.18)) { reader.scrollTo(id, anchor: .center) }
                    }
                    #endif
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func episodeNumber(_ episode: IPTVItem) -> Int {
        episode.episodeNumber ?? ((positions.position(episode.id, in: episodes) ?? 0) + 1)
    }



    /// One episode of the rail: its picture with its number and what was
    /// watched of it, then its name and its length. The card itself is the
    /// one the banner of the player draws over the picture (R3, David, 11/12).
    private func episodeCard(_ episode: IPTVItem, selected: Bool) -> some View {
        let id = "episode:\(episode.id)"
        let number = episodeNumber(episode)
        let focused = focusedID == id
        return EpisodeRailCard(episode: episode, series: item, number: number,
                               history: playback.history.entries[episode.id],
                               selected: selected, focused: focused, tint: sectionTint) {
            selectedEpisodeID = episode.id; setFocus(id); startPlayback()
        }
        #if os(tvOS)
        .background(focusReport(id))
        #endif
        #if os(macOS)
        .focusable()
        #endif
        .focused($nativeFocus, equals: id)
        .focusEffectDisabled()
        #if os(tvOS)
        .fluxPointerTarget(id, $nativeFocus, quiet: true)
        #endif
        .id(id)
        .zIndex(focused ? 1 : 0)
        .accessibilityIdentifier("media-detail-episode-\(episode.id)")
        .accessibilityLabel("Épisode \(number), \(episode.name)")
        .accessibilityHint("Lire cet épisode.")
        .accessibilityAddTraits(selected ? .isSelected : [])
        #if os(macOS)
        .onContinuousHover { pointAtEpisode(episode, phase: $0) }
        #endif
    }

    /// Under the name of an episode: its length, and what was watched of it.
    private func episodeFootnote(_ episode: IPTVItem, history: ViewingHistory.Entry?) -> String {
        EpisodeFacts.footnote(episode, history: history)
    }

    #if os(tvOS)
    /// Control to focus instead of `value` when the remote comes into the
    /// seasons or the episodes from another line: the one selected there.
    /// Entering the seasons on the nearest tab would change the season by
    /// itself. Up from the seasons goes to the main action, whichever key
    /// stands above the tab that was left.
    func columnSelection(entering value: String, from old: String?) -> String? {
        let selected: String?
        if value.hasPrefix("episode:"), old?.hasPrefix("episode:") != true {
            selected = selectedEpisode.map { "episode:\($0.id)" }
        } else if value.hasPrefix("season:"), old?.hasPrefix("season:") != true {
            selected = selectedSeason.map { "season:\($0.number)" }
        } else if old?.hasPrefix("season:") == true, selectedEpisode != nil, !startingPlayback,
                  detailActionRow.contains(value) {
            selected = "play"
        } else { return nil }
        return selected == value ? nil : selected
    }
    #else
    /// Back, the actions, the seasons and the episodes are four lines: up and
    /// down change line, left and right move along it.
    func deskSeriesMove(_ action: RemoteAction) {
        // The narrow sheet has one header, an optional menu and a vertical list.
        let compact = compactSeriesShown
        let actions = compact ? ["back", "favorite", "personal"] : detailActionRow
        let season = compact && seasons.count < 2 ? nil : selectedSeason.map { "season:\($0.number)" }
        let episode = seasonFailed && !compact ? "retry-episodes" : selectedEpisode.map { "episode:\($0.id)" }
        var target = focusedID
        if !compact && focusedID == "back" {
            if action == .down || action == .right { target = actions.first ?? season ?? "back" }
        } else if let index = actions.firstIndex(of: focusedID) {
            switch action {
            case .up: target = "back"
            case .down: target = season ?? episode ?? focusedID
            case .left: target = index > 0 ? actions[index - 1] : focusedID
            case .right: target = actions[min(actions.count - 1, index + 1)]
            default: break
            }
        } else if focusedID == "retry-episodes" {
            if action == .up { target = season ?? actions.first ?? "back" }
        } else if focusedID.hasPrefix("season:"), let number = Int(focusedID.dropFirst("season:".count)),
                  let index = seasons.firstIndex(where: { $0.number == number }) {
            switch action {
            case .up: target = actions.first ?? "back"
            case .down: target = episode ?? focusedID
            case .left: target = "season:\(seasons[max(0, index - 1)].number)"
            case .right: target = "season:\(seasons[min(seasons.count - 1, index + 1)].number)"
            default: break
            }
        } else if focusedID.hasPrefix("episode:") {
            let id = String(focusedID.dropFirst("episode:".count))
            guard let index = positions.position(id, in: episodes) else { setFocus(openingFocus); return }
            switch action {
            case .up where compact && index > 0: target = "episode:\(episodes[index - 1].id)"
            case .down where compact && index + 1 < episodes.count: target = "episode:\(episodes[index + 1].id)"
            case .up: target = season ?? actions.first ?? "back"
            case .left: target = "episode:\(episodes[max(0, index - 1)].id)"
            case .right: target = "episode:\(episodes[min(episodes.count - 1, index + 1)].id)"
            default: break
            }
        } else {
            target = actions.first ?? episode ?? "back"
        }
        keyboardSelection = true
        setFocus(target)
        if target.hasPrefix("episode:") { selectedEpisodeID = String(target.dropFirst("episode:".count)) }
        // Moving along the seasons shows each one's episodes at once.
        if target.hasPrefix("season:"), let number = Int(target.dropFirst("season:".count)) { chooseSeason(number) }
    }
    #endif
}

#endif


private struct FilmCastPhoto: View {
    let person: IPTVPersonCredit
    let index: Int
    @Environment(\.fluxArtwork) private var artworkEnabled
    @State private var bitmap: FluxBitmap?
    @State private var fromDirectory = false

    var body: some View {
        ZStack(alignment: .bottomTrailing) {
            if artworkEnabled, let bitmap {
                Image(decorative: bitmap.image, scale: 1).resizable().scaledToFill()
                    .accessibilityElement().accessibilityLabel("Portrait de \(person.name)")
                    .accessibilityIdentifier("media-detail-cast-portrait-\(index)")
                if fromDirectory {
                    Text("TVmaze").font(Desk.font(.caption2)).padding(3).background(.black.opacity(0.74))
                }
            } else {
                let initials = person.name.split(separator: " ").prefix(2).compactMap(\.first).map(String.init).joined()
                ZStack {
                    Color.white.opacity(0.12)
                    Text(initials).font(Desk.font(.title2, .semibold)).foregroundStyle(.white.opacity(0.83))
                }.accessibilityHidden(true)
            }
        }
        .task(id: artworkEnabled ? person : nil) {
            guard !Task.isCancelled else { return }
            bitmap = nil
            fromDirectory = false
            guard artworkEnabled else { return }
            if let supplied = person.portraitURL, let picture = await ArtworkLoader.load(supplied) {
                if !Task.isCancelled { bitmap = picture }
                return
            }
            #if !FLUX_CATALOG_UI_TESTING
            guard !Task.isCancelled, let url = await FilmCastDirectory.shared.photo(named: person.name),
                  !Task.isCancelled, let picture = await ArtworkLoader.load(url), !Task.isCancelled else { return }
            fromDirectory = true
            bitmap = picture
            #endif
        }
    }
}

/// Send only the credited name. A single exact match is required for a public portrait.
actor FilmCastDirectory {
    static let shared = FilmCastDirectory()
    /// What was answered, from one launch to the next.
    static let memory = PortraitMemory(file: FluxKept.folder("FluxCatalogues").appendingPathComponent("portraits"))
    private struct Hit: Decodable {
        struct Person: Decodable {
            struct Image: Decodable { let medium: URL? }
            let name: String
            let image: Image?
        }
        let person: Person
    }
    private let session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.urlCache = nil
        configuration.timeoutIntervalForRequest = 12
        configuration.timeoutIntervalForResource = 20
        return URLSession(configuration: configuration)
    }()
    /// The names being asked for, once each, and two at a time; how many wait for each.
    private var asking: [String: Task<URL?, Never>] = [:]
    private var waiting: [String: Int] = [:]
    private let gate = ArtworkGate(limit: 2)
    /// It refused, or did not answer: no name is asked for until then.
    private var resting = Date.distantPast

    func photo(named name: String) async -> URL? {
        func normalized(_ text: String) -> String {
            text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: Locale(identifier: "en_US_POSIX"))
                .filter { $0.isLetter || $0.isNumber }
        }
        guard !Task.isCancelled, name.count <= 100,
              name.rangeOfCharacter(from: CharacterSet(charactersIn: "/@?=:#")) == nil else { return nil }
        let wanted = normalized(name)
        guard !wanted.isEmpty else { return nil }
        // Two names that differ by an accent or a space may be two persons: what
        // was answered for the one is not kept for the other.
        let key = name.precomposedStringWithCanonicalMapping.lowercased().split(whereSeparator: \.isWhitespace).joined(separator: " ")
        func safe(_ image: URL?) -> URL? { image?.scheme == "https" && image?.host == "static.tvmaze.com" ? image : nil }
        if let known = Self.memory.address(of: key) { return safe(known) }
        if let running = asking[key] { return await wait(for: running, key: key) }
        guard resting < Date() else { return nil }
        var address = URLComponents(string: "https://api.tvmaze.com/search/people")!
        address.queryItems = [URLQueryItem(name: "q", value: name)]
        guard let url = address.url else { return nil }
        let task = Task { () -> URL? in
            guard await gate.acquire() else { return nil }
            defer { Task { await gate.release() } }
            guard resting < Date() else { return nil }
            let transfer = ArtworkTransfer(limit: 1024 * 1024)
            let answer = await transfer.data(from: url, using: session)
            // Its fiche was closed: the question stops, and says nothing of the directory.
            guard !Task.isCancelled else { return nil }
            guard let data = answer, transfer.isOK,
                  let hits = try? JSONDecoder().decode([Hit].self, from: data) else {
                resting = Date().addingTimeInterval(60)
                return nil
            }
            var match: Hit?
            for hit in hits where normalized(hit.person.name) == wanted {
                if match != nil { match = nil; break }
                match = hit
            }
            guard !Task.isCancelled else { return nil }
            let image = safe(match?.person.image?.medium)
            Self.memory.keep(image, of: key)
            return image
        }
        asking[key] = task
        let image = await wait(for: task, key: key)
        if asking[key] == task { asking[key] = nil; waiting[key] = nil }
        return image
    }
    /// The question stops with the last one who waits for its answer.
    private func wait(for task: Task<URL?, Never>, key: String) async -> URL? {
        waiting[key, default: 0] += 1
        return await withTaskCancellationHandler(operation: { await task.value }, onCancel: {
            Task { await self.leave(task, key: key) }
        })
    }
    private func leave(_ task: Task<URL?, Never>, key: String) {
        guard asking[key] == task, let count = waiting[key] else { return }
        guard count <= 1 else { waiting[key] = count - 1; return }
        // Another fiche that asks from now on asks anew, and not for the answer given up here.
        asking[key] = nil; waiting[key] = nil
        task.cancel()
    }
}

/// The days already printed: each takes a formatter of its own, and a fiche is
/// drawn again at every press.
@MainActor private enum PrintedDays {
    private static var kept: [String: String?] = [:]

    static func text(_ value: String?, language: String) -> String? {
        guard let value else { return nil }
        let key = language + "|" + value
        if let known = kept[key] { return known }
        if kept.count >= 64 { kept.removeAll() }
        let text = TitleFacts.printedDay(value, language: language)
        kept.updateValue(text, forKey: key)
        return text
    }
}
