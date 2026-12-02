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
    @AppStorage(FluxAppearance.glassKey) private var richEffects = FluxAppearance.richDefault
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
    /// Nil at a catalogue boundary; changing a title never wraps the list.
    var onPrevious: (() -> Void)? = nil
    var onNext: (() -> Void)? = nil
    var initialSeasons: [IPTVSeason] = []
    var initialSeasonNumber: Int? = nil
    var initialEpisodeID: String? = nil
    var suspended = false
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
    @StateObject private var trailer = TrailerPreviewController()
    @State private var automaticTrailerCancelled = false
    @State private var excerptURL: URL?
    /// What was learnt on line about the trailer of this title (`TrailerFinder`).
    @State private var trailerPlan: TrailerPlan?
    @State private var seasons: [IPTVSeason] = []
    @State private var selectedEpisodeID: String?
    @State private var seasonLoading = false
    @State private var seasonFailed = false
    @State private var seasonReload = UUID()
    @State private var expandedDescription = false
    @State private var descriptionPage = 0
    @State private var filmSynopsisPage = 0
    @State private var filmSynopsisPageCount = 1
    @State private var castPage = 0
    @State private var castPageCount = 1
    #if os(iOS)
    @State private var filmEdgeReturnID = "play"
    #endif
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
    #endif
    #if os(tvOS)
    /// Control that is being handed the remote, until it says it has it.
    @State private var claiming: String?
    #endif

    init(item: IPTVItem, details: IPTVDetails, close: @escaping () -> Void,
         play: @escaping () -> Void, playEpisode: @escaping (IPTVItem, [IPTVSeason]) -> Void,
         favorite: @escaping (IPTVItem?) -> Void, quickFavorite: @escaping () -> Void, isFavorite: Bool, remoteEvent: MediaDetailRemoteEvent?,
         initialSeasons: [IPTVSeason] = [], initialSeasonNumber: Int? = nil,
         initialEpisodeID: String? = nil, suspended: Bool = false, automaticallyPreview: Bool = true,
         expanded: Bool = true, hero: MediaDetailHero? = nil,
         credits: IPTVTitleCredits = .init(), onPrevious: (() -> Void)? = nil, onNext: (() -> Void)? = nil,
         seasonChanged: @escaping (Int) -> Void = { _ in }) {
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
        self.onPrevious = onPrevious
        self.onNext = onNext
        self.initialSeasons = initialSeasons
        self.initialSeasonNumber = initialSeasonNumber
        self.initialEpisodeID = initialEpisodeID
        self.suspended = suspended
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
    private func askFavorites() { favorite(item.isSeriesCollection ? selectedEpisode : nil) }
    private var selectedEpisode: IPTVItem? {
        episodes.first(where: { $0.id == selectedEpisodeID }) ?? episodes.first
    }
    private var synopsis: String {
        let value = details.synopsis?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return value.isEmpty ? InterfaceLanguage.text("Aucune description fournie pour ce titre.") : value
    }
    private var titleCredits: IPTVTitleCredits {
        credits.fillingMissing(from: IPTVTitleCredits(details: details))
    }
    private var metadata: String {
        [details.year, details.duration, details.genre].compactMap { value in
            guard let text = value?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty, text != "0" else { return nil }
            return text
        }.joined(separator: "  ·  ")
    }
    private var playbackTitle: String {
        guard item.isSeriesCollection else { return item.kind == .live ? "Regarder la chaîne" : "Voir le film" }
        guard let episode = selectedEpisode else { return "Choisir un épisode" }
        let season = episode.seasonNumber ?? selectedSeason?.number ?? 1
        let number = episode.episodeNumber ?? ((episodes.firstIndex(where: { $0.id == episode.id }) ?? 0) + 1)
        return "Voir S\(season) · E\(number)"
    }
    private var selectionKey: String {
        "\(item.id)|\(initialSeasonNumber.map(String.init) ?? "")|\(initialEpisodeID ?? "")|\(seasonReload)"
    }
    private var focusRows: [[String]] {
        if !item.isSeriesCollection {
            var rows = [["back"], (startingPlayback ? [] : ["play"]) + ["favorite"]
                        + (trailerRoute != .unavailable ? ["trailer"] : [])]
            if trailer.phase == .countdown { rows[1].append("trailer-cancel") }
            if trailer.isPresented { rows[1].append("trailer-back") }
            #if os(macOS) || os(tvOS)
            if filmSynopsisPageCount > 1 {
                rows.append((filmSynopsisPage > 0 ? ["synopsis-previous"] : [])
                            + (filmSynopsisPage + 1 < filmSynopsisPageCount ? ["synopsis-next"] : []))
            }
            if castPageCount > 1 {
                rows.append((castPage > 0 ? ["cast-previous"] : [])
                            + (castPage + 1 < castPageCount ? ["cast-next"] : []))
            }
            #endif
            return rows
        }
        #if os(macOS)
        if !expandedDescription {
            let actions = (startingPlayback || (item.isSeriesCollection && selectedEpisode == nil) ? [] : ["play"]) + ["favorite", "description"]
            return [["back"], actions]
        }
        #endif
        var playbackActions: [String] = []
        if !startingPlayback && (!item.isSeriesCollection || selectedEpisode != nil) { playbackActions.append("play") }
        var rows = [["back", "description", "favorite"], playbackActions]
        if seasonFailed { rows.append(["retry-episodes"]) }
        if !episodes.isEmpty { rows.append(episodes.map { "episode:\($0.id)" }) }
        return rows
    }

    var body: some View {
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
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        #if os(iOS)
        .background(Color(red: 0.025, green: 0.035, blue: 0.055))
        #endif
        .foregroundStyle(.white)
        .preferredColorScheme(.dark)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.18), value: expandedDescription)
        .task(id: selectionKey) { await loadEpisodes() }
        .task(id: item.id) {
            guard item.kind == .movie, item.directURL != nil || item.xtreamStreamID != nil else { return }
            excerptURL = try? library.playbackURLs(for: item).first
        }
        .task(id: trailerScheduleKey) { scheduleTrailer() }
        .task(id: trailerLookupKey) { await lookUpTrailer() }
        .onChange(of: initialSeasons) { _, value in
            guard !value.isEmpty else { return }
            seasons = value
            if !episodes.contains(where: { $0.id == selectedEpisodeID }) { selectedEpisodeID = episodes.first?.id }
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
            #if os(iOS)
            if let old, (value == "detail-previous" || value == "detail-next"), focusRows.joined().contains(old) {
                filmEdgeReturnID = old
            }
            #endif
            focusedID = value
            if value.hasPrefix("episode:") { selectedEpisodeID = String(value.dropFirst("episode:".count)) }
            #if os(tvOS)
            // Moving through the seasons shows each one's episodes at once.
            if value.hasPrefix("season:"), let number = Int(value.dropFirst("season:".count)) { chooseSeason(number) }
            #endif
        }
        .onChange(of: scenePhase) { _, phase in
            if phase != .active { suspendTrailer(); cancelHandoff() }
            #if os(tvOS)
            if phase == .active { claimFocus() }
            #endif
        }
        .onChange(of: suspended) { _, value in
            if value { cancelHandoff(); suspendTrailer() }
            #if os(tvOS)
            // A panel above the fiche has closed: the remote returns to the
            // control it left.
            if !value { claimFocus() }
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
            guard value else { claiming = nil; return }
            focusedID = openingFocus
            claimFocus()
        }
        #endif
        .onChange(of: trailer.isPresented) { _, shown in
            if shown { automaticTrailerCancelled = true }
        }
        .onChange(of: trailer.phase) { _, phase in
            if phase == .finished { returnFromTrailer() }
        }
        .onAppear {
            setFocus(openingFocus)
            #if os(tvOS)
            if expanded { claimFocus() }
            #endif
        }
        .onDisappear { cancelHandoff(); trailer.stop() }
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
                .task(id: selectedEpisodeID) {
                    if let id = selectedEpisodeID { reader.scrollTo("episode:\(id)", anchor: .center) }
                }
            }
        }
        .padding(.horizontal, metrics.horizontalPadding).padding(.vertical, metrics.verticalPadding)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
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
            control("favorite", title: isFavorite ? "Dans les favoris" : "Favoris", icon: isFavorite ? "star.fill" : "star", action: askFavorites)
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
                        if trailerRoute != .unavailable {
                            trailerControlWithStatus
                            if trailer.phase == .countdown {
                                control("trailer-cancel", title: "Rester sur la fiche", icon: "pause", iconOnly: !metrics.wide) {
                                    cancelAutomaticTrailer(); setFocus("trailer")
                                }
                            }
                            if trailer.isPresented {
                                control("trailer-back", title: "Revoir la jaquette", icon: "photo", iconOnly: !metrics.wide, action: returnFromTrailer)
                            }
                        }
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
            if item.isSeriesCollection { playbackControl }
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
                #if os(iOS)
                HStack {
                    filmNeighbourControl(previous: true)
                    Spacer()
                    filmNeighbourControl(previous: false)
                }
                #endif
            }
        }
    }
    #endif

    private var descriptionControl: some View {
        control("description", title: "Description complète", icon: "text.alignleft") {
            descriptionPage = 0; expandedDescription = true; setFocus("description-back")
        }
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
        let number = episode.episodeNumber ?? ((episodes.firstIndex(where: { $0.id == episode.id }) ?? 0) + 1)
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
            .background(selected ? Color.cyan.opacity(0.2) : .white.opacity(0.07), in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(focusedID == id ? Color.white : selected ? Color.cyan.opacity(0.85) : Color.white.opacity(0.2), lineWidth: focusedID == id ? 3 : 1))
            .animation(reduceMotion ? nil : .easeOut(duration: 0.16), value: focusedID == id)
        }
        .buttonStyle(MediaDetailEpisodeStyle(highlighted: focusedID == id))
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
            #if os(iOS)
            .font(.system(size: 12, weight: .medium))
            .foregroundStyle(.white.opacity(0.5))
            #else
            .font(.system(size: Desk.tv(20), weight: .medium))
            .foregroundStyle(.white.opacity(0.62))
            #endif
            .frame(maxWidth: .infinity, alignment: .center)
    }

    private func control(_ id: String, title: String, icon: String, primary: Bool = false, iconOnly: Bool = false, action: @escaping () -> Void) -> some View {
        FluxHoldButton(hold: id == "favorite" ? quickFavorite : nil, action: { cancelAutomaticTrailer(); setFocus(id); action() }) {
            Group {
                if iconOnly { Image(systemName: icon).accessibilityLabel(LocalizedStringKey(title)) }
                else { Label(LocalizedStringKey(title), systemImage: icon).lineLimit(1) }
            }
            #if os(tvOS)
            .background(focusReport(id))
            #endif
        }
            .buttonStyle(MediaDetailControlStyle(highlighted: focusedID == id, primary: primary, compact: iconOnly, emphasized: id == "favorite"))
            #if os(macOS)
            .focusable()
            #endif
            .focused($nativeFocus, equals: id)
            .focusEffectDisabled()
            #if os(tvOS)
            .fluxPointerTarget(id, $nativeFocus)
            #endif
            .id(id)
            .accessibilityIdentifier("media-detail-\(id)")
            #if os(tvOS) && FLUX_CATALOG_UI_TESTING
            .background(TVCatalogControlFrameProbe(identifier: "media-detail-\(id)").allowsHitTesting(false))
            #elseif os(macOS) && FLUX_CATALOG_UI_TESTING
            .background(CatalogDetailControlFrameProbe(identifier: "media-detail-\(id)").allowsHitTesting(false))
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

    private var descriptionPages: [String] {
        #if os(iOS)
        let pageLength = 850
        #else
        let pageLength = 520
        #endif
        // Cut once for each synopsis: the screen reads its pages five times.
        return SynopsisPages.reading(synopsis, length: pageLength)
    }
    private var descriptionScreen: some View {
        GeometryReader { geometry in
            #if os(iOS)
            let titleSize: CGFloat = geometry.size.width > 1000 ? 42 : 28
            let textSize: CGFloat = geometry.size.width > 1000 ? 28 : 22
            let contentWidth: CGFloat = 1360
            let wide = geometry.size.width > 1000
            #else
            // What a television shows, at the size of the window of a Mac.
            let titleSize = Desk.tv(44)
            let textSize = Desk.tv(30)
            let contentWidth = Desk.tv(1500)
            let wide = true
            #endif
            VStack(alignment: .leading, spacing: Desk.tv(28)) {
                HStack {
                    control("description-back", title: "Retour à la fiche", icon: "chevron.left", action: closeDescription)
                    Spacer()
                    Text("\(descriptionPage + 1) / \(descriptionPages.count)").font(.system(size: textSize * 0.72, weight: .medium)).foregroundStyle(.white.opacity(0.7))
                }
                Text(item.name).font(.system(size: titleSize, weight: .bold)).lineLimit(2)
                ScrollView {
                    Text(descriptionPages[min(descriptionPage, descriptionPages.count - 1)])
                        .font(.system(size: textSize)).lineSpacing(Desk.tv(10))
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .id(descriptionPage).transition(.opacity)
                        .animation(reduceMotion ? nil : .easeOut(duration: 0.16), value: descriptionPage)
                }.frame(maxHeight: .infinity)
                if descriptionPages.count > 1 {
                    HStack {
                        control("description-previous", title: "Page −", icon: "arrow.left") { moveDescription(-1) }.disabled(descriptionPage == 0)
                        Spacer()
                        control("description-next", title: "Page +", icon: "arrow.right") { moveDescription(1) }.disabled(descriptionPage + 1 >= descriptionPages.count)
                    }
                }
                Text("Haut / Bas : lire la suite  ·  Retour : retrouver la fiche")
                    .font(.system(size: textSize * 0.6)).foregroundStyle(.white.opacity(0.65)).frame(maxWidth: .infinity)
            }
            .padding(wide ? Desk.tv(60) : 24)
            #if os(macOS) || os(tvOS)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(fullScreenBackdrop)
            #else
            .frame(maxWidth: contentWidth).frame(maxWidth: .infinity, maxHeight: .infinity)
            #endif
        }
        #if os(iOS)
        .background(Color(red: 0.025, green: 0.035, blue: 0.055))
        #endif
        #if os(tvOS)
        .onMoveCommand { direction in
            switch direction {
            case .up: moveDescription(-1)
            case .down: moveDescription(1)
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
            if initialSeasons.isEmpty { result = try await library.seasons(for: item) }
            else { result = initialSeasons }
            guard !Task.isCancelled else { return }
            seasons = result; seasonLoading = false
            selectedEpisodeID = episodes.first(where: { $0.id == initialEpisodeID })?.id ?? episodes.first?.id
        } catch {
            guard !Task.isCancelled else { return }
            seasonLoading = false; seasonFailed = true
        }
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
    private var openingFocus: String { item.isSeriesCollection && selectedEpisode == nil ? "back" : "play" }
    #if os(tvOS)
    /// Gives the remote to the selected control, again while the system
    /// declines it: a control that is still appearing cannot take the
    /// focus, and a request the system declined still reads as granted.
    /// Between two requests the system rests the remote on the first
    /// control it finds, which must not be read as a move of the user:
    /// the request is held until the control itself says it has the remote.
    private func claimFocus() {
        let id = focusedID
        claiming = id
        Task { @MainActor in
            for _ in 0..<12 {
                await Task.yield()
                guard claiming == id, focusedID == id, !suspended else { break }
                if FluxFocusLedger.shared.real == "fiche-" + id { break }
                nativeFocus = nil
                await Task.yield()
                guard claiming == id, focusedID == id, !suspended else { break }
                nativeFocus = id
                try? await Task.sleep(nanoseconds: 100_000_000)
            }
            if claiming == id { claiming = nil }
        }
    }
    /// A control of the fiche says when it really has the remote.
    private func focusReport(_ id: String) -> some View {
        DeskFocusReport { FluxFocusLedger.shared.report("fiche-" + id, focused: $0) }
    }
    #endif
    private func closeDescription() {
        expandedDescription = false
        setFocus(item.isSeriesCollection ? "description" : openingFocus)
    }
    private func moveDescription(_ delta: Int) { descriptionPage = max(0, min(descriptionPages.count - 1, descriptionPage + delta)) }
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
        guard !suspended, scenePhase == .active else { return }
        cancelAutomaticTrailer()
        if expandedDescription {
            switch action {
            case .back, .home: closeDescription()
            case .up, .rewind: moveDescription(-1)
            case .down, .forward: moveDescription(1)
            case .left: setFocus(descriptionPages.count > 1 ? "description-previous" : "description-back")
            case .right: setFocus(descriptionPages.count > 1 ? "description-next" : "description-back")
            case .select:
                if focusedID == "description-previous" { moveDescription(-1) }
                else if focusedID == "description-next" { moveDescription(1) }
                else { closeDescription() }
            default: break
            }
            return
        }
        #if os(macOS)
        if item.isSeriesCollection, [.up, .down, .left, .right].contains(action) { deskSeriesMove(action); return }
        if action == .select, focusedID.hasPrefix("season:"), let number = Int(focusedID.dropFirst("season:".count)) {
            chooseSeason(number); return
        }
        #endif
        #if os(iOS)
        if !item.isSeriesCollection, [.up, .down, .left, .right].contains(action) {
            moveWithinFilm(action)
            return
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
            case "favorite": askFavorites()
            case "trailer": operateTrailer()
            case "trailer-back": returnFromTrailer()
            case "trailer-cancel": cancelAutomaticTrailer(); setFocus("trailer")
            #if os(iOS)
            case "detail-previous": moveToNeighbour(previous: true)
            case "detail-next": moveToNeighbour(previous: false)
            #endif
            case "synopsis-previous": moveFilmSynopsis(-1)
            case "synopsis-next": moveFilmSynopsis(1)
            case "cast-previous": moveCast(-1)
            case "cast-next": moveCast(1)
            case "description": descriptionPage = 0; expandedDescription = true; setFocus("description-back")
            case "retry-episodes": seasonReload = UUID()
            default: startPlayback()
            }
        #if os(iOS)
        case .previous: if !item.isSeriesCollection { moveToNeighbour(previous: true) }
        case .next: if !item.isSeriesCollection { moveToNeighbour(previous: false) }
        #endif
        default: break
        }
    }

    #if os(iOS)
    /// Horizontal arrows first visit the controls of the current row, then
    /// the visible edge arrow. Only a second outward press changes the film.
    private func moveWithinFilm(_ action: RemoteAction) {
        if focusedID == "detail-previous" || focusedID == "detail-next" {
            let previous = focusedID == "detail-previous"
            if action == (previous ? .left : .right) { moveToNeighbour(previous: previous); return }
            let central = focusRows.flatMap { $0 }
            let target: String
            if action == .up { target = "back" }
            else if action == .down { target = focusRows.last?.first ?? openingFocus }
            else { target = central.contains(filmEdgeReturnID) ? filmEdgeReturnID : openingFocus }
            setFocus(target)
            return
        }
        if let row = focusRows.first(where: { $0.contains(focusedID) }) {
            if action == .left, row.first == focusedID, onPrevious != nil {
                filmEdgeReturnID = focusedID; setFocus("detail-previous"); return
            }
            if action == .right, row.last == focusedID, onNext != nil {
                filmEdgeReturnID = focusedID; setFocus("detail-next"); return
            }
        }
        if let target = RemoteNavigation.move(from: focusedID, action: action, rows: focusRows) { setFocus(target) }
    }

    private func moveToNeighbour(previous: Bool) {
        guard !suspended, !startingPlayback,
              let change = previous ? onPrevious : onNext else { return }
        cancelHandoff(); cancelAutomaticTrailer(); trailer.stop()
        change()
    }

    #endif

    private func moveFilmSynopsis(_ delta: Int) {
        guard filmSynopsisPageCount > 1 else { setFocus(openingFocus); return }
        filmSynopsisPage = max(0, min(filmSynopsisPageCount - 1, filmSynopsisPage + delta))
        if focusedID == "synopsis-next", filmSynopsisPage + 1 >= filmSynopsisPageCount { setFocus("synopsis-previous") }
        if focusedID == "synopsis-previous", filmSynopsisPage == 0 { setFocus("synopsis-next") }
        #if os(tvOS)
        claimFocus()
        #endif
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

    /// The best trailer known at this moment: a stream of the provider, a
    /// video that is still on line, a trailer found elsewhere, and at last an
    /// excerpt of the film itself (`TrailerPlan`).
    private var trailerRoute: TrailerPreviewRoute {
        let provider = providerTrailer
        var plan = trailerPlan ?? TrailerPlan(provider: provider)
        plan.provider = provider
        plan.excerpt = excerptURL
        let route = plan.route(playsYouTube: TrailerPreviewController.playsYouTube)
        if TrailerPreviewController.supports(route) { return route }
        return excerptURL.map(TrailerPreviewRoute.excerpt) ?? .unavailable
    }

    /// The countdown starts again when the title, its trailer as the provider
    /// names it or the state of the fiche changes, and when a trailer becomes
    /// playable at all. What is learnt on line meanwhile does not start it
    /// again: the countdown plays the best route known when it ends.
    private var trailerScheduleKey: String {
        "\(item.id)|\((details.trailerURL ?? item.details.trailerURL)?.absoluteString ?? "")|\(excerptURL != nil)|\(expanded)|\(suspended)|\(scenePhase == .active)|\(automaticTrailerCancelled)|\(TrailerPreviewController.supports(trailerRoute))"
    }

    private func scheduleTrailer() {
        guard item.kind == .movie, !item.isSeriesCollection, expanded, !suspended, scenePhase == .active,
              !automaticTrailerCancelled, !expandedDescription,
              TrailerPreviewController.supports(trailerRoute) else { trailer.cancelCountdown(); return }
        trailer.schedule { (trailerRoute, excerptURL) }
    }

    /// One question per film, asked once the fiche has settled. Series are
    /// not asked for: the collection of the archive holds trailers of films.
    private var trailerLookupKey: String {
        "\(item.id)|\((details.trailerURL ?? item.details.trailerURL)?.absoluteString ?? "")|\(expanded)"
    }

    private func lookUpTrailer() async {
        if trailerPlan != nil { trailerPlan = nil }
        guard item.kind == .movie, !item.isSeriesCollection, expanded, TrailerFinder.enabled else { return }
        let provider = providerTrailer
        if case .native = provider { return }
        try? await Task.sleep(nanoseconds: 350_000_000)
        guard !Task.isCancelled else { return }
        let year = TrailerTitleMatch.year(in: details.year ?? item.details.year ?? "")
        let language = InterfaceLanguage.resolve(UserDefaults.standard.string(forKey: InterfaceLanguage.preferenceKey) ?? "system")
        let plan = await TrailerFinder.shared.plan(provider: provider, title: item.name, year: year, excerpt: nil, interfaceLanguage: language)
        guard !Task.isCancelled else { return }
        if plan.found != nil || plan.providerGone { trailerPlan = plan }
    }

    private func cancelAutomaticTrailer() {
        if !automaticTrailerCancelled { automaticTrailerCancelled = true }
        trailer.cancelCountdown()
        if focusedID == "trailer-cancel" { setFocus("trailer") }
    }

    private func suspendTrailer() {
        returnFromTrailer()
    }

    private func operateTrailer() {
        if trailer.isPresented && trailer.phase != .failed { trailer.togglePlayback() }
        else {
            cancelAutomaticTrailer()
            trailer.start(trailerRoute, fallback: excerptURL)
        }
    }

    private func returnFromTrailer() {
        cancelAutomaticTrailer()
        trailer.stop()
        if focusedID == "trailer-back" { setFocus("trailer") }
    }

    private var trailerActionTitle: String {
        if case .excerpt = trailerRoute { return "Extrait du film" }
        return "Bande-annonce"
    }

    private var trailerControl: some View {
        let title = !trailer.isPresented ? trailerActionTitle : trailer.phase == .failed ? "Réessayer" : trailer.phase == .paused ? "Reprendre" : "Pause"
        return control("trailer", title: title, icon: trailer.isPresented && trailer.phase == .playing ? "pause.fill" : "play.rectangle", action: operateTrailer)
    }

    @ViewBuilder private var trailerStatus: some View {
        if let started = trailer.countdownStartedAt {
            MediaTrailerCountdown(startedAt: started)
                .frame(width: Desk.tv(76))
        } else if trailer.phase == .loading {
            ProgressView().controlSize(.small)
                .accessibilityLabel("Chargement de l’aperçu")
        }
    }

    private var trailerControlWithStatus: some View {
        HStack(spacing: Desk.tv(10)) {
            trailerControl
            trailerStatus
        }
    }

    #if os(iOS)
    @ViewBuilder private func filmNeighbourControl(previous: Bool) -> some View {
        if item.kind == .movie {
            let id = previous ? "detail-previous" : "detail-next"
            let available = previous ? onPrevious != nil : onNext != nil
            control(id, title: previous ? "Film précédent" : "Film suivant",
                    icon: previous ? "chevron.left" : "chevron.right", iconOnly: true) {
                moveToNeighbour(previous: previous)
            }
            .disabled(!available)
            .accessibilityHint(available ? "Afficher la fiche de ce film sans revenir au catalogue." : "Fin de cette sélection de films.")
        }
    }

    #endif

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

    private var filmMedia: some View {
        VStack(spacing: Desk.tv(12)) {
            GeometryReader { slot in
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
                .frame(width: slot.size.width, height: slot.size.height)
            }
        }
    }

    @ViewBuilder private var trailerPicture: some View {
        if trailer.phase == .failed {
            VStack(spacing: Desk.tv(20)) {
                Image(systemName: "play.slash").font(Desk.font(.largeTitle))
                Text(trailer.errorMessage ?? "Bande-annonce indisponible.")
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
            if let decoder = trailer.vlcExcerpt {
                FilmExcerptSurface(decoder: decoder)
                    .allowsHitTesting(false).accessibilityIdentifier("media-detail-trailer-video")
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
    }
    private static var cached: (key: Key, pages: [String])?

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
private struct MediaTrailerCountdown: View {
    let startedAt: Date
    var body: some View {
        TimelineView(.animation(minimumInterval: 0.05)) { timeline in
            let elapsed = max(0, timeline.date.timeIntervalSince(startedAt))
            let remaining = max(0, Int(ceil(TrailerPreviewController.countdownDuration - elapsed)))
            VStack(alignment: .leading, spacing: Desk.tv(6)) {
                Text("\(remaining) s")
                    .font(Desk.font(.caption, .semibold)).monospacedDigit()
                ProgressView(value: min(1, elapsed / TrailerPreviewController.countdownDuration))
                    .tint(.cyan)
            }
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
    private var format: CasePackageFormat { .resolve(year: year) }

    var body: some View {
        GeometryReader { geometry in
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
                    .shadow(color: .black.opacity(0.55), radius: 14, x: resting ? 12 : 3, y: resting ? 14 : 4)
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
    var emphasized = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.isEnabled) private var isEnabled
    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: Desk.tv(16), style: .continuous)
        #if os(iOS)
        let ink = emphasized ? Color.yellow : .white
        let fill = primary ? Color.cyan.opacity(highlighted ? 0.4 : 0.28)
            : emphasized ? Color.yellow.opacity(highlighted ? 0.25 : 0.15)
            : .white.opacity(highlighted ? 0.16 : 0.05)
        #else
        let ink = primary ? Color(white: 0.09) : emphasized ? Color(red: 1, green: 0.84, blue: 0.45) : .white
        let fill = primary ? Color.white.opacity(highlighted ? 1 : 0.92)
            : emphasized ? Color(red: 0.21, green: 0.15, blue: 0.06).opacity(0.88)
            : .black.opacity(highlighted ? 0.50 : 0.33)
        #endif
        configuration.label
            .minimumScaleFactor(emphasized ? 0.8 : 1)
            #if os(iOS)
            .font(.system(size: 16, weight: emphasized ? .bold : .semibold))
            .padding(.horizontal, compact ? 12 : 19).padding(.vertical, compact ? 12 : 14)
            .frame(minWidth: emphasized ? 120 : nil, minHeight: 44)
            #else
            // The keys of a television, at the size of the window of a Mac.
            .font(.system(size: Desk.tv(22), weight: emphasized ? .bold : .semibold))
            .padding(.horizontal, Desk.tv(compact ? 8 : 18)).padding(.vertical, Desk.tv(12))
            .frame(minWidth: emphasized ? Desk.tv(150) : compact ? Desk.tv(48) : nil, minHeight: Desk.tv(66))
            #if os(macOS)
            .frame(minWidth: primary || emphasized ? 100 : nil, minHeight: primary || emphasized ? 44 : nil)
            #endif
            #endif
            .foregroundStyle(ink.opacity(isEnabled ? 1 : 0.5))
            .background(fill, in: shape)
            .fluxWindow(radius: Desk.tv(16))
            .overlay(shape.strokeBorder(highlighted && isEnabled ? .white
                : emphasized ? .yellow.opacity(0.65) : .white.opacity(0.2), lineWidth: highlighted && isEnabled ? 3 : emphasized ? 2 : 1))
            #if os(macOS) || os(tvOS)
            .overlay {
                if highlighted && isEnabled {
                    shape.inset(by: -Desk.tv(4)).stroke(.white, lineWidth: Desk.tv(2))
                        .shadow(color: .black.opacity(0.75), radius: Desk.tv(2))
                        .allowsHitTesting(false)
                }
            }
            #endif
            .opacity(configuration.isPressed ? 0.82 : 1)
            .contentShape(RoundedRectangle(cornerRadius: Desk.tv(16)))
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.16), value: highlighted)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

private struct MediaDetailEpisodeStyle: ButtonStyle {
    let highlighted: Bool
    /// Scale of the episode under the pointer or the focus.
    var lift: CGFloat = 1.016
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.985 : highlighted && !reduceMotion ? lift : 1)
            .opacity(configuration.isPressed ? 0.85 : 1)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.16), value: highlighted)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.12), value: configuration.isPressed)
            .fluxFocusLift(highlighted, in: RoundedRectangle(cornerRadius: Desk.tv(16)), grow: 1, angle: 1.5)
    }
}

#if os(macOS) || os(tvOS)
// MARK: - Desk fiche (Mac and Apple TV): a glass sheet over the blurred catalogue

extension MediaDetailPresentation {
    private var sectionTint: Color {
        if item.isSeriesCollection { return Color(red: 0.78, green: 0.70, blue: 1) }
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
            if let year = yearText(details.year) { chip(year, symbol: "calendar") }
            if let duration = durationText(details.duration) { chip(duration, symbol: "clock") }
            if let rating = ratingText(details.rating) { chip(rating, symbol: "star.fill", tint: .yellow) }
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
        return VStack(alignment: .leading, spacing: Desk.tv(18)) {
            HStack(spacing: Desk.tv(20)) {
                control("back", title: "Retour au catalogue", icon: "chevron.left", action: dismiss)
                kindBadge
                Spacer(minLength: Desk.tv(12))
            }
            .deskFocusSection()
            HStack(alignment: .top, spacing: gap) {
                filmInformation
                filmMedia.frame(width: mediaWidth)
            }
            .frame(maxHeight: .infinity)
            if !titleCredits.cast.isEmpty {
                filmCastStrip.frame(height: min(Desk.tv(240), max(Desk.tv(154), sheet.height * 0.21)))
            }
            controlsHint
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .padding(.horizontal, padding)
        .padding(.vertical, Desk.tv(20))
        .frame(width: sheet.width, height: sheet.height)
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
        VStack(alignment: .leading, spacing: Desk.tv(10)) {
            Text(item.name)
                .font(.system(size: Desk.tv(53), weight: .bold)).tracking(-0.7)
                .lineLimit(2).fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
                .accessibilityIdentifier("media-detail-title")
            chips
            HStack(spacing: Desk.tv(12)) {
                playbackControl
                control("favorite", title: isFavorite ? "Dans les favoris" : "Favoris",
                        icon: isFavorite ? "star.fill" : "star", action: askFavorites)
                if trailerRoute != .unavailable { trailerControlWithStatus }
                if trailer.phase == .countdown {
                    control("trailer-cancel", title: "Rester sur la fiche", icon: "xmark", iconOnly: true) {
                        cancelAutomaticTrailer(); setFocus("trailer")
                    }
                } else if trailer.isPresented {
                    control("trailer-back", title: "Revoir la jaquette", icon: "photo", iconOnly: true, action: returnFromTrailer)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .deskFocusSection()
            progressNote(for: item.id)
            Divider().overlay(.white.opacity(0.18))
            filmSynopsisReader.frame(minHeight: Desk.tv(150), maxHeight: .infinity).layoutPriority(1)
            filmCrew
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    /// Pages use the actual width, font and available height. Short stories
    /// are shown whole; longer ones continue here without another panel.
    private var filmSynopsisReader: some View {
        GeometryReader { geometry in
            let fontSize = Desk.tv(24)
            let gap = Desk.tv(7)
            let titleHeight = Desk.tv(23)
            let navigationHeight = Desk.tv(66)
            let room = max(fontSize * 1.25, geometry.size.height - titleHeight - gap * 2)
            let pages = MediaDetailReading.pages(synopsis, width: geometry.size.width,
                                                height: room, navigationHeight: navigationHeight + gap,
                                                fontSize: fontSize, lineSpacing: Desk.tv(5))
            let current = max(0, min(filmSynopsisPage, pages.count - 1))
            VStack(alignment: .leading, spacing: gap) {
                Text("SYNOPSIS").font(Desk.font(.caption, .bold)).tracking(1.3)
                    .foregroundStyle(.white.opacity(0.82)).frame(height: titleHeight, alignment: .leading)
                Text(pages[current])
                    .font(.system(size: fontSize)).lineSpacing(Desk.tv(5))
                    .foregroundStyle(.white.opacity(0.94))
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityLabel("Synopsis")
                    .accessibilityValue(pages[current])
                    .accessibilityIdentifier("media-detail-synopsis")
                Spacer(minLength: 0)
                if pages.count > 1 {
                    HStack(spacing: Desk.tv(14)) {
                        control("synopsis-previous", title: "Page précédente du synopsis", icon: "chevron.left", iconOnly: true) { moveFilmSynopsis(-1) }
                            .disabled(current == 0)
                        Text("\(current + 1) / \(pages.count)")
                            .font(Desk.font(.caption)).monospacedDigit()
                            .accessibilityIdentifier("media-detail-synopsis-page")
                        control("synopsis-next", title: "Lire la suite du synopsis", icon: "chevron.right", iconOnly: true) { moveFilmSynopsis(1) }
                            .disabled(current + 1 >= pages.count)
                        Spacer(minLength: 0)
                    }
                    .frame(height: navigationHeight)
                    .deskFocusSection()
                }
            }
            #if os(tvOS) && FLUX_CATALOG_UI_TESTING
            .background(TVCatalogSynopsisProbe(identifier: "media-detail-synopsis", text: pages[current],
                                               page: current, count: pages.count).allowsHitTesting(false))
            #endif
            .onChange(of: pages.count, initial: true) { _, count in
                filmSynopsisPageCount = count
                filmSynopsisPage = min(filmSynopsisPage, count - 1)
                if count == 1, focusedID.hasPrefix("synopsis-") { setFocus(openingFocus) }
                else if count > 1, focusedID == "synopsis-next", filmSynopsisPage + 1 >= count { setFocus("synopsis-previous") }
                else if count > 1, focusedID == "synopsis-previous", filmSynopsisPage == 0 { setFocus("synopsis-next") }
            }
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

    // MARK: Series: seasons, episodes from top to bottom, then the episode

    private func seriesSheet(_ sheet: CGSize) -> some View {
        let padding = Desk.pt(26), gap = Desk.pt(12)
        let inner = CGSize(width: sheet.width - padding * 2, height: sheet.height - padding * 2)
        #if os(tvOS)
        // Five seasons stay in view under a case that remains readable.
        let left: CGFloat = 310, backHeight: CGFloat = 66, boxHeight: CGFloat = 300
        let right = min(600, max(440, inner.width * 0.35))
        #else
        let left: CGFloat = 232, backHeight: CGFloat = 48
        let right = min(470, max(320, inner.width * 0.35))
        let boxHeight = min(320, max(282, inner.height * 0.46))
        #endif
        return ZStack(alignment: .topLeading) {
            HStack(alignment: .top, spacing: Desk.pt(22)) {
                    VStack(alignment: .leading, spacing: gap) {
                        control("back", title: "Retour", icon: "chevron.left", action: dismiss)
                            .frame(height: backHeight, alignment: .leading)
                        Color.clear.frame(height: boxHeight)
                        seasonList
                    }.frame(width: left).deskFocusSection()
                    episodeColumn.deskFocusSection()
                    episodePanel.padding(Desk.pt(14))
                        .background(.black.opacity(0.64), in: RoundedRectangle(cornerRadius: Desk.pt(20), style: .continuous))
                        .frame(width: right).deskFocusSection()
            }
            .padding(padding)
            MediaDetailCaseArtwork(item: item, year: caseYear, expanded: expanded, hero: hero, showsFormat: false, sideMargin: 14)
                .frame(width: left, height: boxHeight)
                .padding(.leading, padding).padding(.top, padding + backHeight + gap)
        }
        .frame(width: sheet.width, height: sheet.height, alignment: .topLeading)
        .background(readingScrim.ignoresSafeArea())
        #if FLUX_CATALOG_UI_TESTING && os(macOS)
        .background(CatalogDetailControlFrameProbe(identifier: "media-detail-fullscreen").allowsHitTesting(false))
        #endif
    }

    private var seasonList: some View {
        ScrollViewReader { reader in
            ScrollView {
                VStack(alignment: .leading, spacing: Desk.pt(5)) {
                    ForEach(seasons) { season in seasonRow(season) }
                }.padding(.vertical, 2)
            }
            .onAppear { if let number = selectedSeason?.number { reader.scrollTo("season:\(number)", anchor: .center) } }
            .onChange(of: selectedSeason?.number) { _, number in
                if let number { reader.scrollTo("season:\(number)", anchor: .center) }
            }
        }
    }

    private func seasonRow(_ season: IPTVSeason) -> some View {
        let id = "season:\(season.number)"
        let selected = season.number == selectedSeason?.number
        let focused = focusedID == id
        let shape = RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous)
        return Button { setFocus(id); chooseSeason(season.number) } label: {
            HStack(spacing: Desk.pt(8)) {
                Text(seasonTitle(season)).font(Desk.font(.callout, selected ? .semibold : .regular)).lineLimit(1)
                Spacer(minLength: 4)
                Text("\(season.episodes.count)").font(Desk.font(.caption).monospacedDigit()).foregroundStyle(.white.opacity(0.78))
                if selected { Image(systemName: "checkmark").font(Desk.font(.caption, .bold)).foregroundStyle(sectionTint) }
            }
            .padding(.horizontal, Desk.pt(12)).padding(.vertical, Desk.pt(10))
            .background(selected ? sectionTint.opacity(0.28) : .white.opacity(focused ? 0.13 : 0.04), in: shape)
            .overlay(shape.strokeBorder(focused ? Color.white.opacity(0.8) : .clear, lineWidth: Desk.pt(2)).allowsHitTesting(false))
            #if os(tvOS)
            .background(focusReport(id))
            #endif
            .contentShape(shape)
        }
        .buttonStyle(FluxBareButtonStyle())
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
        .accessibilityIdentifier("media-detail-season-\(season.number)")
        .accessibilityLabel("\(seasonTitle(season)), \(season.episodes.count) épisodes")
        .accessibilityValue(selected ? "Sélectionnée" : "")
        #if os(macOS)
        .onHover { inside in if inside { focusedID = id } }
        #endif
    }

    func chooseSeason(_ number: Int) {
        guard number != selectedSeason?.number, seasons.contains(where: { $0.number == number }) else { return }
        seasonChanged(number)
    }

    private var episodeColumn: some View {
        VStack(alignment: .leading, spacing: Desk.pt(10)) {
            kindBadge
            Text(item.name)
                .font(.system(size: Desk.size(30), weight: .bold)).tracking(-0.45)
                .lineLimit(1).fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
            HStack(alignment: .firstTextBaseline, spacing: Desk.pt(10)) {
                Text(seasonTitle(selectedSeason)).font(Desk.font(.title3, .semibold)).accessibilityAddTraits(.isHeader)
                if !episodes.isEmpty {
                    Text(InterfaceLanguage.text("Épisodes") + " · " + String(episodes.count))
                        .font(Desk.font(.callout)).foregroundStyle(.white.opacity(0.78))
                }
            }
            if seasonLoading {
                HStack(spacing: 12) { ProgressView(); Text("Chargement des épisodes…") }.font(Desk.font(.headline))
            } else if seasonFailed {
                control("retry-episodes", title: "Réessayer les épisodes", icon: "arrow.clockwise") { seasonReload = UUID() }
            } else if episodes.isEmpty {
                Text("Aucun épisode fourni pour cette saison.").font(Desk.font(.body)).foregroundStyle(.secondary)
            } else {
                ScrollViewReader { reader in
                    ScrollView {
                        LazyVStack(spacing: Desk.pt(7)) {
                            ForEach(episodes) { episode in episodeRow(episode) }
                        }.padding(.horizontal, Desk.pt(8)).padding(.vertical, Desk.pt(6))
                    }
                    .onAppear { if let id = selectedEpisodeID { reader.scrollTo("episode:\(id)", anchor: .center) } }
                    #if os(tvOS)
                    // The focus engine places the list when the sheet opens:
                    // bring the selected episode into view once it has settled.
                    .task(id: selectedSeason?.number) {
                        try? await Task.sleep(nanoseconds: 150_000_000)
                        guard !Task.isCancelled, let id = selectedEpisode?.id else { return }
                        // A lazy list knows a row that is not built yet by the
                        // identity of its episode, not by the name given to its view.
                        reader.scrollTo(id, anchor: .center)
                    }
                    #endif
                    .onChange(of: selectedSeason?.number) { _, _ in
                        if let id = selectedEpisodeID ?? episodes.first?.id { reader.scrollTo("episode:\(id)", anchor: .top) }
                    }
                    .task(id: selectedEpisodeID) {
                        await Task.yield()
                        guard !Task.isCancelled, keyboardSelection, let id = selectedEpisodeID else { return }
                        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.18)) { reader.scrollTo("episode:\(id)", anchor: .center) }
                    }
                }
                .background(.black.opacity(0.18), in: RoundedRectangle(cornerRadius: Desk.pt(18), style: .continuous))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func episodeNumber(_ episode: IPTVItem) -> Int {
        episode.episodeNumber ?? ((episodes.firstIndex(where: { $0.id == episode.id }) ?? 0) + 1)
    }

    private func episodeRow(_ episode: IPTVItem) -> some View {
        let id = "episode:\(episode.id)"
        let selected = episode.id == selectedEpisodeID
        let focused = focusedID == id
        let shape = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
        let history = playback.history.entries[episode.id]
        let episodeLabel = InterfaceLanguage.format("Épisode %lld", episodeNumber(episode))
        return Button {
            selectedEpisodeID = episode.id; setFocus(id); startPlayback()
        } label: {
            HStack(spacing: Desk.pt(12)) {
                Color.black.opacity(0.4)
                    .frame(width: Desk.pt(116), height: Desk.pt(65))
                    .overlay {
                        ArtworkView(url: episode.backdropURL ?? episode.logoURL ?? item.logoURL, fit: false) {
                            Image(systemName: "play.rectangle").font(Desk.font(.title3)).foregroundStyle(.white.opacity(0.5))
                        }
                    }
                    .clipShape(RoundedRectangle(cornerRadius: Desk.pt(9), style: .continuous))
                VStack(alignment: .leading, spacing: Desk.pt(4)) {
                    if episode.name.compare(episodeLabel, options: [.caseInsensitive, .diacriticInsensitive]) != .orderedSame {
                        Text(episodeLabel).font(Desk.system(12, .semibold)).foregroundStyle(sectionTint)
                    }
                    Text(episode.name).font(Desk.system(15, .semibold)).lineLimit(2)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if let history, history.resumable { ProgressView(value: history.fraction).tint(sectionTint).frame(height: 3) }
                }
                if history?.completed == true {
                    Label("Vu", systemImage: "checkmark.circle.fill").font(Desk.font(.caption, .bold))
                }
                if let duration = durationText(episode.details.duration) {
                    Text(duration).font(Desk.font(.caption).monospacedDigit()).foregroundStyle(.white.opacity(0.80))
                }
                Image(systemName: "play.fill").font(Desk.font(.caption)).foregroundStyle(.white.opacity(selected ? 0.95 : 0))
            }
            .padding(Desk.pt(9))
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(selected ? sectionTint.opacity(0.26) : .white.opacity(0.06), in: shape)
            .overlay(shape.strokeBorder(focused ? Color.white.opacity(0.9) : selected ? sectionTint.opacity(0.7) : Color.white.opacity(0.10),
                                        lineWidth: focused ? Desk.pt(2) : 1).allowsHitTesting(false))
            #if os(tvOS)
            .background(focusReport(id))
            #endif
            .contentShape(shape)
        }
        .buttonStyle(MediaDetailEpisodeStyle(highlighted: focused, lift: Self.television ? 1.02 : 1.035))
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
        .zIndex(focused ? 1 : 0)
        .accessibilityIdentifier("media-detail-episode-\(episode.id)")
        .accessibilityLabel("Épisode \(episodeNumber(episode)), \(episode.name)")
        .accessibilityHint("Lire cet épisode.")
        .accessibilityAddTraits(selected ? .isSelected : [])
        #if os(macOS)
        .onContinuousHover { pointAtEpisode(episode, phase: $0) }
        #endif
    }

    /// Picture of the selected episode. Under a pointer it also starts it; a
    /// remote has the play control for that, and no focus without a highlight.
    @ViewBuilder private func episodeStill(_ episode: IPTVItem, season: Int) -> some View {
        let frame = RoundedRectangle(cornerRadius: Desk.pt(18), style: .continuous)
        let picture = Color.black.opacity(0.45)
            .aspectRatio(16.0 / 9.0, contentMode: .fit)
            .overlay {
                ArtworkView(url: episode.backdropURL ?? episode.logoURL ?? item.backdropURL ?? item.logoURL, fit: false) {
                    Image(systemName: "play.rectangle").font(.system(size: Desk.pt(44), weight: .light)).foregroundStyle(.white.opacity(0.45))
                }
            }
            .clipShape(frame)
            .overlay(frame.strokeBorder(.white.opacity(0.28), lineWidth: 1).allowsHitTesting(false))
            .overlay(alignment: .bottomLeading) {
                Text("S\(season) · E\(episodeNumber(episode))")
                    .font(Desk.system(12, .bold)).tracking(0.6)
                    .padding(.horizontal, Desk.pt(10)).padding(.vertical, Desk.pt(6))
                    .background(.black.opacity(0.7), in: Capsule()).padding(Desk.pt(12))
            }
            .shadow(color: .black.opacity(0.45), radius: 18, x: 0, y: 10)
            .contentShape(frame)
        #if os(tvOS)
        picture.layoutPriority(1).accessibilityHidden(true)
        #else
        Button { startPlayback() } label: { picture }
            .buttonStyle(FluxBareButtonStyle())
            .accessibilityLabel("Lire l’épisode \(episodeNumber(episode))")
        #endif
    }

    private func episodeSynopsis(_ episode: IPTVItem, lines: Int?) -> some View {
        Text(clean(episode.details.synopsis) ?? synopsis)
            .font(Desk.system(15)).lineSpacing(Desk.pt(4)).foregroundStyle(.white.opacity(0.9))
            .lineLimit(lines).fixedSize(horizontal: false, vertical: lines != nil)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var episodePanel: some View {
        VStack(alignment: .leading, spacing: Desk.pt(12)) {
            if let episode = selectedEpisode {
                episodeStill(episode, season: episode.seasonNumber ?? selectedSeason?.number ?? 1)
                Text(episode.name).font(Desk.system(23, .bold)).lineLimit(2)
                    .fixedSize(horizontal: false, vertical: true)
                DeskFlow(spacing: Desk.pt(8)) {
                    if let duration = durationText(episode.details.duration ?? details.duration) { chip(duration, symbol: "clock") }
                    if let year = yearText(details.year) { chip(year, symbol: "calendar") }
                    if let rating = ratingText(episode.details.rating ?? details.rating) { chip(rating, symbol: "star.fill", tint: .yellow) }
                    ForEach(genres.prefix(2), id: \.self) { genre in chip(genre) }
                }
                HStack(spacing: Desk.pt(8)) {
                    playbackControl
                    control("favorite", title: isFavorite ? "Dans les favoris" : "Favoris", icon: isFavorite ? "star.fill" : "star", action: askFavorites)
                    control("description", title: "Description complète", icon: "text.alignleft", iconOnly: true) {
                        descriptionPage = 0; expandedDescription = true; setFocus("description-back")
                    }
                }
                progressNote(for: episode.id)
                Divider().overlay(.white.opacity(0.18))
                #if os(tvOS)
                ViewThatFits(in: .vertical) {
                    episodeSynopsis(episode, lines: 6)
                    episodeSynopsis(episode, lines: 4)
                    episodeSynopsis(episode, lines: 3)
                    episodeSynopsis(episode, lines: 2)
                    episodeSynopsis(episode, lines: 1)
                }
                .frame(maxHeight: .infinity, alignment: .top)
                #else
                ScrollView { episodeSynopsis(episode, lines: nil).padding(.trailing, 6) }
                #endif
            } else {
                Text(seasonLoading ? "Chargement…" : "Choisissez un épisode.").font(Desk.font(.title3)).foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    #if os(tvOS)
    /// Row to focus instead of `value` when the remote comes into the seasons
    /// or the episodes from another column: the one selected there. Entering
    /// the seasons on the nearest row would change the season by itself.
    func columnSelection(entering value: String, from old: String?) -> String? {
        let selected: String?
        if value.hasPrefix("episode:"), old?.hasPrefix("episode:") != true {
            selected = selectedEpisode.map { "episode:\($0.id)" }
        } else if value.hasPrefix("season:"), old?.hasPrefix("season:") != true {
            selected = selectedSeason.map { "season:\($0.number)" }
        } else { return nil }
        return selected == value ? nil : selected
    }
    #else
    /// Seasons, episodes and actions are three columns: left and right change
    /// column, up and down move inside it.
    func deskSeriesMove(_ action: RemoteAction) {
        let seasonIDs = seasons.map { "season:\($0.number)" }
        let episodeIDs = episodes.map { "episode:\($0.id)" }
        let actions = (startingPlayback || selectedEpisode == nil ? [] : ["play"]) + ["favorite", "description"]
        let season = selectedSeason.map { "season:\($0.number)" }
        let episode = selectedEpisodeID.map { "episode:\($0)" }.flatMap { episodeIDs.contains($0) ? $0 : nil } ?? episodeIDs.first
        var target = focusedID
        if focusedID == "back" {
            if action == .down { target = season ?? seasonIDs.first ?? "back" }
            else if action == .right { target = episode ?? actions.first ?? "back" }
        } else if let index = seasonIDs.firstIndex(of: focusedID) {
            switch action {
            case .up: target = index > 0 ? seasonIDs[index - 1] : "back"
            case .down: target = seasonIDs[min(seasonIDs.count - 1, index + 1)]
            case .right: target = episode ?? actions.first ?? focusedID
            default: break
            }
        } else if let index = episodeIDs.firstIndex(of: focusedID) {
            switch action {
            case .up: target = episodeIDs[max(0, index - 1)]
            case .down: target = episodeIDs[min(episodeIDs.count - 1, index + 1)]
            case .left: target = season ?? "back"
            case .right: target = actions.first ?? focusedID
            default: break
            }
        } else if let index = actions.firstIndex(of: focusedID) {
            switch action {
            case .left: target = index > 0 ? actions[index - 1] : episode ?? season ?? "back"
            case .right: target = actions[min(actions.count - 1, index + 1)]
            default: break
            }
        } else {
            target = episode ?? actions.first ?? "back"
        }
        keyboardSelection = true
        setFocus(target)
        if target.hasPrefix("episode:") { selectedEpisodeID = String(target.dropFirst("episode:".count)) }
        // Moving through the seasons shows each one's episodes at once.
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
            if let bitmap {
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
            bitmap = nil
            fromDirectory = false
            guard artworkEnabled else { return }
            if let supplied = person.portraitURL, let picture = await ArtworkLoader.load(supplied) {
                if !Task.isCancelled { bitmap = picture }
                return
            }
            #if !FLUX_CATALOG_UI_TESTING
            guard !Task.isCancelled, let url = await FilmCastDirectory.shared.photo(named: person.name),
                  let picture = await ArtworkLoader.load(url), !Task.isCancelled else { return }
            fromDirectory = true
            bitmap = picture
            #endif
        }
    }
}

/// Send only the credited name. A single exact match is required for a public portrait.
private actor FilmCastDirectory {
    static let shared = FilmCastDirectory()
    private struct Hit: Decodable {
        struct Person: Decodable {
            struct Image: Decodable { let medium: URL? }
            let name: String
            let image: Image?
        }
        let person: Person
    }
    private var cache: [String: [URL]] = [:]
    private let session = URLSession(configuration: .ephemeral)

    func photo(named name: String) async -> URL? {
        func normalized(_ text: String) -> String {
            text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: Locale(identifier: "en_US_POSIX"))
                .filter { $0.isLetter || $0.isNumber }
        }
        let key = normalized(name)
        guard !key.isEmpty, name.count <= 100, name.rangeOfCharacter(from: CharacterSet(charactersIn: "/@?=:#")) == nil else { return nil }
        if let cached = cache[key] { return cached.first }
        var address = URLComponents(string: "https://api.tvmaze.com/search/people")!
        address.queryItems = [URLQueryItem(name: "q", value: name)]
        guard let url = address.url,
              let (data, response) = try? await session.data(from: url),
              (response as? HTTPURLResponse)?.statusCode == 200, !Task.isCancelled,
              let hits = try? JSONDecoder().decode([Hit].self, from: data) else { return nil }
        let exact = hits.filter { normalized($0.person.name) == key }
        let image = exact.count == 1 ? exact[0].person.image?.medium : nil
        let safe = image?.scheme == "https" && image?.host == "static.tvmaze.com" ? image : nil
        if cache.count >= 2048 { cache.removeAll(keepingCapacity: true) }
        cache[key] = safe.map { [$0] } ?? []
        return safe
    }
}
