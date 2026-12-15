import SwiftUI
import AVFoundation

#if os(macOS) || os(tvOS)

/// The name under which the remote and the keys know a tile of the home
/// screen: the same title may stand on the shelves of two places.
struct HomeTileFocus: Equatable {
    private static let prefix = "home-tile-"
    let place: HomePlace
    let tile: String

    var id: String { Self.prefix + place.name + "-" + tile }

    init(_ place: HomePlace, _ tile: String) {
        self.place = place; self.tile = tile
    }
    init?(_ id: String?) {
        guard let id, id.hasPrefix(Self.prefix) else { return nil }
        let name = id.dropFirst(Self.prefix.count)
        guard let dash = name.firstIndex(of: "-"), let place = HomePlace(name: String(name[..<dash])) else { return nil }
        self.place = place
        tile = String(name[name.index(after: dash)...])
    }
}

// MARK: - What the shelves hold

/// The shelves of the home screen, one for each destination of its bar and
/// for each thing that the user keeps there. They are made again when what
/// they show has changed; the films and the series of a list are looked
/// through apart from the screen, once for each list.
@MainActor final class HomeShelfModel: ObservableObject {
    @Published private(set) var shelves: [HomePlace: HomeShelf] = [:]
    private struct Pick { let source: IPTVLibrary.HomeSource; let items: [IPTVItem]; let newest: Bool }
    private var picks: [IPTVMediaKind: Pick] = [:]
    private var asked: [IPTVMediaKind: (source: IPTVLibrary.HomeSource, task: Task<Void, Never>)] = [:]
    private var hidden: [DockEntry] = []

    /// - Parameter hidden: what the bar has no room for.
    func refresh(_ library: IPTVLibrary, playback: PlaybackController, language: String, hidden: [DockEntry]) {
        self.hidden = hidden
        for kind in [IPTVMediaKind.movie, .series] {
            guard let source = library.homeSource(kind, language: language) else {
                asked[kind]?.task.cancel()
                asked[kind] = nil; picks[kind] = nil
                continue
            }
            // Never show the previous catalogue while the new pick is made.
            if picks[kind]?.source != source { picks[kind] = nil }
            guard picks[kind] == nil, asked[kind]?.source != source else { continue }
            asked[kind]?.task.cancel()
            let session = library.personalSession
            let task = Task { @MainActor [weak self, weak library, weak playback] in
                guard !Task.isCancelled, let library, library.personalSession == session,
                      library.homeSource(kind, language: InterfaceLanguage.current) == source else {
                    if !Task.isCancelled { self?.asked[kind] = nil }
                    return
                }
                let found = await library.homeTitles(kind, from: source)
                guard !Task.isCancelled, let self, let playback else { return }
                self.asked[kind] = nil
                let current = InterfaceLanguage.current
                guard library.personalSession == session, library.homeSource(kind, language: current) == source else { return }
                self.picks[kind] = Pick(source: source, items: found.items, newest: found.newest)
                self.build(library, history: playback.history, language: current)
            }
            asked[kind] = (source, task)
        }
        build(library, history: playback.history, language: language)
    }

    private func build(_ library: IPTVLibrary, history: ViewingHistory, language: String) {
        var next: [HomePlace: HomeShelf] = [:]
        let resume = library.unfinishedTitles(history: history)
        let preferences = library.personalProfile.preferences
        func show(_ item: FluxDockItem, _ shelf: HomeShelf) {
            guard item != .settings && item != .search else { if !shelf.isEmpty { next[.destination(item)] = shelf }; return }
            func section(_ group: HomeShelf.Group) -> String {
                switch group.part {
                case .resume: return "continue"
                case .channels, .list: return group.key?.hasPrefix("collection:") == true ? "collections"
                    : group.key?.hasPrefix("smart:") == true ? "smart" : group.key == "followed" ? "followed" : "favorites"
                case .live: return "live"
                default: return "recent"
                }
            }
            let ordered = preferences.homeSections.flatMap { key in shelf.groups.filter { section($0) == key } }
            let selected = HomeShelf(ordered.map { group in
                guard preferences.availableMinutes > 0 else { return group }
                let tiles = group.tiles.filter { tile in
                    guard let title = tile.item, title.kind != .live else { return true }
                    if let id = tile.resume?.playedID, let entry = history.entries[id], entry.resumable {
                        return entry.duration - entry.seconds <= Double(preferences.availableMinutes * 60)
                    }
                    guard let minutes = CatalogQuery.minutes(title.details.duration) else { return false }
                    return minutes <= preferences.availableMinutes
                }
                return HomeShelf.Group(group.part, shape: group.shape, name: group.name, key: group.key, tiles: tiles)
            })
            if !selected.isEmpty { next[.destination(item)] = selected }
        }
        func titles(_ kind: IPTVMediaKind) -> HomeShelf {
            let pick = picks[kind]
            let base = HomeShelf.titles(resume: resume.filter { $0.item?.kind == kind },
                                    newest: pick?.newest == true ? pick?.items ?? [] : [], discover: pick?.newest == false ? pick?.items ?? [] : [])
            var groups = base.groups
            if kind == .series {
                let items = library.personalProfile.followedSeries.lazy.compactMap { library.catalogItem(id: $0.id) }
                let unread = library.personalProfile.followedSeries.reduce(0) { $0 + $1.newEpisodeIDs.count }
                let name = personalText("Séries suivies", "Followed series") + (unread == 0 ? "" : " · +" + String(unread))
                groups.append(HomeShelf.Group(.list, shape: .cover, name: name, key: "followed",
                                              tiles: items.prefix(16).map { HomeTile(.title($0)) }))
            }
            for list in library.ruleLists where list.kind == kind {
                let order = library.listOrder(list.id) ?? []
                let ids = order.prefix(16).compactMap { library.catalogItem(id: $0) }
                groups.append(HomeShelf.Group(.list, shape: .cover, name: list.name, key: list.id, tiles: ids.map { HomeTile(.title($0)) }))
            }
            return HomeShelf(preferences.homeSections.flatMap { key in groups.filter { group in
                switch group.part {
                case .resume: return key == "continue"
                case .list: return key == (group.key == "followed" ? "followed" : group.key?.hasPrefix("smart:") == true ? "smart" : "collections")
                default: return key == "recent"
                }
            } })

        }
        // A list can appear on three shelves in this same update.
        let stacks = Set(library.displayDockShelf.stacks)
        var previews: [String: [IPTVItem]] = [:]
        func firstTitles(_ list: FavoritePreset, _ limit: Int) -> [IPTVItem] {
            if let items = previews[list.id] { return Array(items.prefix(limit)) }
            let count = stacks.contains(list.id) ? HomeShelf.folderLimit : max(HomeShelf.listTitles, limit)
            let items = contents(of: list, library, limit: count)
            previews[list.id] = items
            return Array(items.prefix(limit))
        }
        show(.movie, titles(.movie))
        show(.series, titles(.series))
        if let source = library.homeSource(.live, language: language) {
            let recent = library.visibleDockShelf.recents.filter { $0.target == .channel && $0.sourceID == library.selectedSourceID }
                .compactMap { library.catalogItem(id: $0.itemID) }.filter { !AdultCategory.matches($0.group) }
            var favorites: [IPTVItem] = []
            var channels = Set<String>()
            for list in library.presets.lists(for: .live) {
                for item in firstTitles(list, HomeShelf.channelLimit) where channels.insert(item.id).inserted {
                    favorites.append(item)
                }
                if channels.count >= HomeShelf.channelLimit { break }
            }
            let category = library.homeChannels(from: source)
            show(.live, HomeShelf.channels(recent: recent, favorites: favorites, category: category.items, name: category.name))
        }
        var lists: [(id: String, name: String, kind: IPTVMediaKind, items: [IPTVItem])] = []
        for list in library.presets.lists {
            let items = firstTitles(list, HomeShelf.listTitles)
            guard !items.isEmpty else { continue }
            // Under « Favoris », the list of each kind is named by its kind,
            // which the shelf writes in the language of the interface.
            let name = list.id == FavoritePresets.defaultID(for: list.kind)
                ? (list.kind == .live ? "Chaînes" : list.kind == .movie ? "Films" : "Séries") : list.name
            lists.append((list.id, name, list.kind, items))
            if lists.count == HomeShelf.listLimit { break }
        }
        show(.favorites, HomeShelf.lists(lists))
        let films = picks[.movie] ?? picks[.series]
        show(.search, HomeShelf.searches(library.recentSearches, films: films?.items ?? [], newest: films?.newest ?? true))
        show(.settings, HomeShelf.pages(PlaybackSettingsView.Page.allCases.map(\.rawValue)))
        for (place, shelf) in kept(library, history: history, unfinished: resume, firstTitles: firstTitles) where !shelf.isEmpty { next[place] = shelf }
        if next != shelves { shelves = next }
    }

    /// What stands in large above the icons that the user keeps in the bar:
    /// what was watched last, and what a folder or a list holds.
    private func kept(_ library: IPTVLibrary, history: ViewingHistory, unfinished: [HomeTile],
                      firstTitles: (FavoritePreset, Int) -> [IPTVItem]) -> [HomePlace: HomeShelf] {
        var next: [HomePlace: HomeShelf] = [:]
        let dock = library.visibleDockShelf, source = library.selectedSourceID
        let seen = Dictionary(uniqueKeysWithValues: IPTVMediaKind.allCases.map {
            ($0, library.watchedTitles($0, history: history, limit: HomeShelf.folderLimit))
        })
        for kind in IPTVMediaKind.allCases { next[.recents(kind)] = HomeShelf.watched(seen, first: kind) }
        next[.resume] = HomeShelf.watched(seen, first: nil, unfinished: unfinished)

        func titles(of listID: String, limit: Int) -> (list: FavoritePreset, tiles: [HomeTile])? {
            guard let list = library.displayList(id: listID) else { return nil }
            // What was watched shows how much of it, and goes on from there.
            switch AutoShelf(listID: listID)?.content {
            case .watched: return (list, (seen[list.kind] ?? []).filter { $0.item.map { list.itemIDs.contains($0.id) } ?? false }.prefix(limit).map { $0 })
            case .unfinished: return (list, unfinished.filter { $0.item.map { list.itemIDs.contains($0.id) } ?? false }.prefix(limit).map { $0 })
            case .newest, nil: break
            }
            let items = library.listOrder(listID).map { $0.lazy.compactMap { library.catalogItem(id: $0) }.prefix(limit).map { $0 } }
                ?? firstTitles(list, limit)
            return (list, items.map { HomeTile(.title($0)) })
        }
        func name(_ list: FavoritePreset) -> String { list.isDefault ? InterfaceLanguage.text(list.name) : list.name }
        func titles(under folder: DockSection) -> (id: String, name: String, tiles: [HomeTile]) {
            (folder.id, folder.name, dock.titles(under: folder.id, sourceID: source).lazy.compactMap { library.keptTile($0) }.prefix(HomeShelf.listTitles).map { $0 })
        }
        for section in dock.sections where section.parentID == nil {
            next[.folder(section.id)] = HomeShelf.folder(section.shortcuts.lazy.compactMap { library.keptTile($0) }.prefix(HomeShelf.folderLimit).map { $0 },
                                                         inside: dock.folders(in: section.id).prefix(HomeShelf.listLimit).map(titles(under:)))
        }
        for id in library.displayDockShelf.stacks {
            guard let shown = titles(of: id, limit: HomeShelf.folderLimit) else { continue }
            next[.list(id)] = HomeShelf.list(id: id, name: name(shown.list), kind: shown.list.kind, tiles: shown.tiles)
        }
        if !hidden.isEmpty {
            let own = hidden.lazy.compactMap { $0.shortcut.flatMap { library.keptTile($0) } }.prefix(HomeShelf.folderLimit)
            next[.more] = HomeShelf.folder(Array(own), inside: hidden.compactMap { entry in
                switch entry {
                case .folder(let id): return dock.section(id: id).map(titles(under:))
                case .stack(let id): return titles(of: id, limit: HomeShelf.listTitles).map { (id, name($0.list), $0.tiles) }
                case .destination, .shortcut, .resume, .recent, .more: return nil
                }
            })
        }
        return next
    }

    /// The first titles of a list, in the order of their names: a list keeps them in none.
    private func contents(of list: FavoritePreset, _ library: IPTVLibrary, limit: Int) -> [IPTVItem] {
        library.favoriteContents(list).lazy.compactMap { library.catalogItem(id: $0) }.filter { $0.kind == list.kind }
            .sortedPrefix(limit) { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }
}

/// What the home screen remembers without showing it.
@MainActor final class HomeShelfMemory {
    /// The tile that the remote left on each shelf, or the title of the
    /// icon that it was on.
    var tiles: [HomePlace: String] = [:]
    /// The rows in which the channels stand on the screen.
    var screenRows = 2
    /// The icon of the bar that the remote came up from.
    var icon: String?
    /// The destination that stood behind when a title was opened from its tile.
    var left: FluxDockItem?
    /// The shelf that comes once the remote rests on its icon.
    var follow: Task<Void, Never>?
    var awaited: HomePlace = .more
    /// The places shown, the last one last.
    var recency: [HomePlace] = []
    /// Whether the shelf of the selected destination is on the screen.
    var shown = false

    /// The picture of a channel, on its way from its tile to the player.
    private var picture: (id: String, player: AVPlayer)?
    private var pictureRelease: Task<Void, Never>?
    func discardPicture() {
        pictureRelease?.cancel()
        pictureRelease = nil
        picture?.player.replaceCurrentItem(with: nil)
        picture = nil
    }
    func keepPicture(_ player: AVPlayer, of id: String) {
        if picture?.player !== player { discardPicture() }
        else { pictureRelease?.cancel() }
        picture = (id, player)
        // Nobody took it: it does not go on playing unseen.
        pictureRelease = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 1_500_000_000)
            guard !Task.isCancelled, let self, let left = self.picture else { return }
            left.player.replaceCurrentItem(with: nil)
            self.picture = nil
        }
    }
    func takePicture(of id: String) -> AVPlayer? {
        guard let kept = picture else { return nil }
        pictureRelease?.cancel()
        pictureRelease = nil
        picture = nil
        guard kept.id == id else { kept.player.replaceCurrentItem(with: nil); return nil }
        return kept.player
    }
}

// MARK: - Where they stand

/// The lengths of the shelves, in a window or on a television.
struct HomeShelfMetrics: Equatable {
    /// What a tile grows by under the remote.
    static let grow: CGFloat = 1.07

    let unit: CGFloat
    let cover: CGSize
    /// The rows in which the channels stand: two, where a picture of a half
    /// of the height is still worth looking at.
    let screenRows: Int
    /// The picture of a channel and its lines.
    let screen: CGSize
    /// The plate of a name.
    let plate: CGSize
    let margin: CGFloat

    var gap: CGFloat { 26 * unit }
    var groupGap: CGFloat { 54 * unit }
    var rowGap: CGFloat { 26 * unit }
    /// The name of a part of the shelf, and what stands under it.
    var heading: CGFloat { 30 * unit }
    var headingGap: CGFloat { 22 * unit }
    var height: CGFloat { heading + headingGap + cover.height }

    init(height: CGFloat, unit: CGFloat, margin: CGFloat) {
        self.unit = unit; self.margin = margin
        cover = CGSize(width: (height * 2 / 3).rounded(), height: height)
        let row = ((height - 26 * unit) / 2).rounded(.down)
        func screen(_ height: CGFloat, text: CGFloat) -> CGSize {
            let picture = max(1, height - HomeChannelTile.captionHeight(unit: unit, text: text))
            return CGSize(width: (picture * 16 / 9).rounded(), height: height)
        }
        let small = screen(row, text: 1)
        screenRows = small.width >= 250 * unit ? 2 : 1
        self.screen = screenRows == 2 ? small : screen(min(height, 284 * unit).rounded(.down), text: HomeChannelTile.largeText)
        plate = CGSize(width: max(250 * unit, small.width), height: row)
    }
    /// How large the lines of a channel are.
    var screenText: CGFloat { screenRows == 2 ? 1 : HomeChannelTile.largeText }
}

/// Where the home screen draws the name of what is selected and its shelf.
struct HomeShelfPlace: Equatable {
    let metrics: HomeShelfMetrics
    let headlineTop: CGFloat
    let headlineHeight: CGFloat
    let shelfTop: CGFloat

    /// Between the line at the top of the screen and the icons of the bar at
    /// their largest; nil where that leaves no room for a shelf.
    init?(size: CGSize, top: CGFloat, foot: CGFloat, unit: CGFloat, margin: CGFloat) {
        let headline = 158 * unit, between = 26 * unit, heading = 52 * unit
        let room = foot - 22 * unit - top - 8 * unit - headline - between - heading
        let height = min(430 * unit, room)
        guard height >= 190 * unit, size.width >= 700 * unit else { return nil }
        metrics = HomeShelfMetrics(height: height.rounded(), unit: unit, margin: margin)
        // What is left over goes above the name, then under the shelf.
        let spare = max(0, room - height)
        headlineTop = top + 8 * unit + spare * 0.4
        headlineHeight = headline
        shelfTop = headlineTop + headline + between
    }
}

// MARK: - A shelf

struct HomeShelfView: View {
    let shelf: HomeShelf
    let place: HomePlace
    let metrics: HomeShelfMetrics
    /// The tile that the keys are on; a television shows its own focus.
    let selected: String?
    let favorites: Set<String>
    let accent: Color
    let reduceMotion: Bool
    @FluxSetting(FluxAppearance.motionKey) private var motion = FluxAppearance.motionDefault
    /// A television that is asked for no movement shows the selected tile at
    /// once, as the dock does (P5, mission 0.9.64).
    private var still: Bool { reduceMotion || !motion }
    /// The channel under the remote shows its picture, as in the list.
    let preview: LiveTVPreviewController
    let focus: FocusState<String?>.Binding
    let programme: (IPTVItem, Date) -> EPGProgramme?
    let activate: (HomeTile) -> Void
    let hold: (HomeTile) -> Void
    let hover: (HomeTile, Bool) -> Void

    /// The room that a tile takes when it grows, out of the frame of the list.
    private var bleed: CGFloat { 24 * metrics.unit }

    var body: some View {
        ScrollViewReader { reader in
            ScrollView(.horizontal) {
                HStack(alignment: .top, spacing: metrics.groupGap) {
                    ForEach(shelf.groups) { group in groupView(group) }
                }
                .padding(.horizontal, metrics.margin)
                .padding(.vertical, bleed)
            }
            .scrollIndicators(.hidden)
            .scrollClipDisabled()
            .frame(height: metrics.height + 2 * bleed)
            .padding(.vertical, -bleed)
            #if os(macOS)
            .onChange(of: selected) { _, id in
                guard let id else { return }
                withAnimation(reduceMotion ? nil : .easeOut(duration: 0.2)) { reader.scrollTo(id) }
            }
            #endif
        }
        #if os(tvOS)
        .focusSection()
        #endif
    }

    private func groupView(_ group: HomeShelf.Group) -> some View {
        VStack(alignment: .leading, spacing: metrics.headingGap) {
            heading(group)
                .font(.system(size: 21 * metrics.unit, weight: .semibold)).lineLimit(1)
                .foregroundStyle(.white.opacity(0.92))
                .shadow(color: .black.opacity(0.7), radius: 6, y: 1)
                .frame(height: metrics.heading, alignment: .bottomLeading)
                .accessibilityAddTraits(.isHeader)
            HStack(alignment: .top, spacing: metrics.gap) {
                ForEach(group.columns(screens: metrics.screenRows), id: \.first?.id) { column in
                    VStack(alignment: .leading, spacing: metrics.rowGap) {
                        ForEach(column) { tile in button(tile, shape: group.shape) }
                    }
                }
            }
        }
    }

    private func heading(_ group: HomeShelf.Group) -> Text {
        switch group.part {
        case .resume: Text("À reprendre")
        case .channels: Text("Vos chaînes")
        case .live: group.name.map { Text(verbatim: InterfaceLanguage.text($0)) } ?? Text("En direct")
        case .newest: Text("Derniers ajouts")
        case .discover: Text("À découvrir")
        case .watched: Text(LocalizedStringKey(AutoShelf(watched: group.kind ?? .live).title))
        case .kept: Text(LocalizedStringKey(Self.name(of: group.kind ?? .live)))
        case .list: Self.namedByKind(group) ? Text(LocalizedStringKey(group.name ?? "")) : Text(verbatim: Self.name(of: group))
        case .queries: Text("Recherches récentes")
        case .pages: Text("Toutes les pages")
        }
    }

    /// What a folder keeps, named by its kind.
    private static func name(of kind: IPTVMediaKind) -> String {
        switch kind {
        case .live: "Chaînes"
        case .movie: "Films"
        case .series: "Séries"
        }
    }
    /// The name of a folder, and the kind of these titles where it holds several.
    private static func name(of group: HomeShelf.Group) -> String {
        [group.name, group.kind.map { InterfaceLanguage.text(name(of: $0)) }].compactMap { $0 }.joined(separator: " · ")
    }
    /// The list of each kind, named by its kind; the user names the others.
    private static func namedByKind(_ group: HomeShelf.Group) -> Bool {
        [IPTVMediaKind.live, .movie, .series].contains { FavoritePresets.defaultID(for: $0) == group.key }
    }

    // MARK: A tile

    private func button(_ tile: HomeTile, shape: HomeShelf.Shape) -> some View {
        let id = HomeTileFocus(place, tile.id).id
        return FluxHoldButton(hold: tile.item.map { _ in { hold(tile) } }, action: { activate(tile) },
                              holdLabel: "Favoris et listes", holdHint: "Maintenir pour choisir les favoris et les listes.") {
            FluxFocused(id: id, logical: selected == id) { focused in
                face(tile, shape: shape, focused: focused)
                    .scaleEffect(focused && !reduceMotion ? HomeShelfMetrics.grow : 1)
                    .animation(still ? nil : .easeOut(duration: 0.14), value: focused)
            }
        }
        .buttonStyle(FluxBareButtonStyle()).fluxFocus(focus, id: id, quiet: true).id(id)
        .accessibilityLabel(label(tile))
        .accessibilityIdentifier(id)
        #if os(macOS)
        .onHover { inside in hover(tile, inside) }
        .contextMenu {
            if let item = tile.item {
                Button(item.kind == .live ? "Regarder" : "Ouvrir", systemImage: "play.fill") { activate(tile) }
                Button("Favoris et listes", systemImage: "star") { hold(tile) }
            }
        }
        #endif
    }

    private func label(_ tile: HomeTile) -> Text {
        switch tile.content {
        case .title(let item): Text(verbatim: tile.resume?.title ?? item.name)
        case .query(let text): Text(verbatim: text)
        case .page(let name): Text(LocalizedStringKey(PlaybackSettingsView.Page(rawValue: name)?.title ?? name))
        }
    }

    @ViewBuilder private func face(_ tile: HomeTile, shape: HomeShelf.Shape, focused: Bool) -> some View {
        switch tile.content {
        case .title(let item):
            if shape == .screen { channel(item, focused: focused) } else { cover(tile, item: item, focused: focused) }
        case .query(let text):
            plate(symbol: "magnifyingglass", tint: accent, text: Text(verbatim: text), focused: focused)
        case .page(let name):
            let page = PlaybackSettingsView.Page(rawValue: name)
            plate(symbol: page?.icon ?? "gearshape", tint: page?.tint ?? accent, text: Text(LocalizedStringKey(page?.title ?? name)), focused: focused)
        }
    }

    private func cover(_ tile: HomeTile, item: IPTVItem, focused: Bool) -> some View {
        CatalogSleeveArtwork(item: item, titled: true, fillsCell: true)
            .frame(width: metrics.cover.width, height: metrics.cover.height)
            .overlay(alignment: .bottom) {
                // The season or the episode it stands for, and what of it was watched.
                let badge = tile.resume?.badge
                if badge != nil || tile.progress != nil {
                    VStack(alignment: .leading, spacing: 8 * metrics.unit) {
                        if let badge {
                            // « ÉP. », the badge of an episode without a number, is a key.
                            Text(LocalizedStringKey(badge)).font(.system(size: 18 * metrics.unit, weight: .semibold)).foregroundStyle(.white)
                        }
                        if let progress = tile.progress { bar(progress) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 14 * metrics.unit).padding(.bottom, 14 * metrics.unit).padding(.top, 40 * metrics.unit)
                    .background(LinearGradient(colors: [.clear, .black.opacity(0.85)], startPoint: .top, endPoint: .bottom))
                    .clipShape(UnevenRoundedRectangle(bottomLeadingRadius: CatalogSleeveArtwork.radius, bottomTrailingRadius: CatalogSleeveArtwork.radius))
                }
            }
            .overlay(alignment: .topTrailing) {
                if favorites.contains(item.id) {
                    Image(systemName: "star.fill").font(.system(size: 18 * metrics.unit)).foregroundStyle(.yellow)
                        .padding(8 * metrics.unit).background(.black.opacity(0.75), in: Circle()).padding(10 * metrics.unit)
                }
            }
            .overlay { if focused { FluxSelectionFrame(radius: CatalogSleeveArtwork.radius) } }
            .contentShape(Rectangle())
    }

    private func bar(_ progress: Double) -> some View {
        Capsule().fill(.white.opacity(0.28))
            .frame(height: 5 * metrics.unit)
            .overlay(alignment: .leading) {
                GeometryReader { geometry in
                    Capsule().fill(.white).frame(width: geometry.size.width * CGFloat(min(1, max(0.03, progress))))
                }
            }
    }

    /// A channel, and what it broadcasts now: told again every minute.
    private func channel(_ item: IPTVItem, focused: Bool) -> some View {
        TimelineView(.everyMinute) { context in
            let now = programme(item, context.date)
            HomeChannelTile(item: item, favorite: favorites.contains(item.id), focused: focused, accent: accent,
                            size: metrics.screen, unit: metrics.unit, text: metrics.screenText,
                            programme: now, progress: now.map { $0.fraction(at: context.date) }, preview: preview)
        }
    }

    private func plate(symbol: String, tint: Color, text: Text, focused: Bool) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Image(systemName: symbol).font(.system(size: 38 * metrics.unit, weight: .medium)).foregroundStyle(tint)
                .frame(height: 46 * metrics.unit)
            Spacer(minLength: 4)
            text.font(.system(size: 22 * metrics.unit, weight: .semibold)).foregroundStyle(.white)
                .lineLimit(2).minimumScaleFactor(0.8).multilineTextAlignment(.leading)
        }
        .padding(20 * metrics.unit)
        .frame(width: metrics.plate.width, height: metrics.plate.height, alignment: .leading)
        .fluxWindow(radius: 18 * metrics.unit)
        .overlay { if focused { FluxSelectionFrame(radius: 18 * metrics.unit) } }
        .contentShape(Rectangle())
    }
}

/// A channel of a shelf: its logo, or its picture once the remote rests on
/// it, its name, and what it broadcasts.
private struct HomeChannelTile: View {
    /// In one row the tiles are larger, and so are their lines.
    static let largeText: CGFloat = 1.28
    private static func name(_ unit: CGFloat, _ text: CGFloat) -> CGFloat { 18 * unit * text }
    private static func line(_ unit: CGFloat, _ text: CGFloat) -> CGFloat { 15 * unit * text }
    private static func gap(_ unit: CGFloat) -> CGFloat { 7 * unit }
    /// The lines under the picture: the frames of the texts use these same
    /// heights, whatever the font of the platform.
    static func captionHeight(unit: CGFloat, text: CGFloat) -> CGFloat {
        gap(unit) + (name(unit, text) + line(unit, text)) * 1.25 + unit
    }

    let item: IPTVItem
    let favorite: Bool
    let focused: Bool
    let accent: Color
    let size: CGSize
    let unit: CGFloat
    let text: CGFloat
    let programme: EPGProgramme?
    let progress: Double?
    let preview: LiveTVPreviewController

    private var picture: CGSize { CGSize(width: size.width, height: size.height - Self.captionHeight(unit: unit, text: text)) }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: LiveTVChannelTile.radius, style: .continuous)
        VStack(alignment: .leading, spacing: 0) {
            ZStack(alignment: .topLeading) {
                LinearGradient(colors: [Color(red: 0.13, green: 0.15, blue: 0.20), Color(red: 0.04, green: 0.05, blue: 0.07)],
                               startPoint: .top, endPoint: .bottom)
                ArtworkView(url: item.logoURL, fit: true, size: .logo) {
                    Image(systemName: "tv").font(.system(size: 34 * unit * text, weight: .light)).foregroundStyle(.white.opacity(0.45))
                }
                .frame(width: picture.width * 0.54, height: picture.height * 0.56)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                if focused { LiveTVTilePreview(preview: preview, itemID: item.id) }
                if favorite {
                    Image(systemName: "star.fill").font(.system(size: 15 * unit * text)).foregroundStyle(.yellow)
                        .padding(7 * unit * text).background(.black.opacity(0.75), in: Circle()).padding(9 * unit)
                        .frame(maxWidth: .infinity, alignment: .topTrailing)
                }
                if let progress {
                    Rectangle().fill(.white.opacity(0.24)).frame(height: 5 * unit)
                        .overlay(alignment: .leading) { Rectangle().fill(accent).frame(width: picture.width * CGFloat(min(1, max(0.02, progress)))) }
                        .frame(maxHeight: .infinity, alignment: .bottom)
                }
            }
            .frame(width: picture.width, height: picture.height)
            .clipShape(shape)
            .overlay { shape.strokeBorder(.white.opacity(0.12), lineWidth: 1).allowsHitTesting(false) }
            .overlay { if focused { FluxSelectionFrame(radius: LiveTVChannelTile.radius) } }
            Text(verbatim: item.name)
                .font(.system(size: Self.name(unit, text), weight: focused ? .semibold : .medium))
                .foregroundStyle(.white.opacity(focused ? 1 : 0.92))
                .lineLimit(1).minimumScaleFactor(0.8)
                .shadow(color: .black.opacity(0.7), radius: 4 * unit, y: 1)
                .frame(height: Self.name(unit, text) * 1.25, alignment: .leading)
                .padding(.top, Self.gap(unit)).padding(.horizontal, 4 * unit)
            // A channel without a category has « Sans catégorie », a key.
            Text(verbatim: programme?.title ?? InterfaceLanguage.text(item.group))
                .font(.system(size: Self.line(unit, text)))
                .foregroundStyle(.white.opacity(0.76))
                .lineLimit(1)
                .shadow(color: .black.opacity(0.7), radius: 4 * unit, y: 1)
                .frame(height: Self.line(unit, text) * 1.25, alignment: .leading)
                .padding(.top, unit).padding(.horizontal, 4 * unit)
        }
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .contentShape(Rectangle())
    }
}

// MARK: - The name of what is selected

/// What the home screen says of its selection: a place and what it holds,
/// or a title and what is known of it.
struct HomeHeadline: Equatable {
    let id: String
    let title: String
    let line: String
    /// A title of a shelf, whose details are read in full once the selection
    /// rests on it.
    var tile: HomeTile? = nil
    var programme: EPGProgramme? = nil
}

struct HomeHeadlineView: View {
    let headline: HomeHeadline
    @ObservedObject var stage: SelectionStage
    let unit: CGFloat
    /// The list is on its way: what it holds is not known yet.
    let loading: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8 * unit) {
            text(headline.title)
                .font(.system(size: (headline.tile == nil ? 58 : 46) * unit, weight: .bold)).tracking(-1.1 * unit)
                .lineLimit(1).minimumScaleFactor(0.5)
                .accessibilityAddTraits(.isHeader)
            if let item = headline.tile?.item {
                details(item)
            } else if !headline.line.isEmpty {
                text(headline.line).font(.system(size: 23 * unit, weight: .medium)).foregroundStyle(.white.opacity(0.88)).lineLimit(1)
                    .opacity(loading ? 0 : 1)
            }
        }
        .foregroundStyle(.white)
        .shadow(color: .black.opacity(0.65), radius: 12 * unit, y: 3 * unit)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("home-headline")
    }

    /// A place of the bar is named in the words of the interface; a tile by
    /// its source, or already in the language of the interface.
    private func text(_ value: String) -> Text {
        headline.tile == nil ? Text(LocalizedStringKey(value)) : Text(verbatim: value)
    }

    @ViewBuilder private func details(_ item: IPTVItem) -> some View {
        let known = stage.info(for: item).details
        let line = headline.line.isEmpty ? facts(known, group: item.group) : headline.line
        HStack(spacing: 14 * unit) {
            // The line may be the category of a title without one: « Sans catégorie », a key.
            Text(InterfaceLanguage.text(line)).lineLimit(1)
            if item.kind != .live, let rating = TitleFacts.rating(known.rating) {
                Text("Note \(rating)").font(.system(size: 19 * unit, weight: .semibold))
                    .padding(.horizontal, 10 * unit).padding(.vertical, 3 * unit)
                    .background(.white.opacity(0.18), in: Capsule())
            }
        }
        .font(.system(size: 22 * unit, weight: .medium)).foregroundStyle(.white.opacity(0.88))
        if let story = item.kind == .live ? headline.programme?.summary ?? headline.programme?.subtitle : TitleFacts.clean(known.synopsis) {
            Text(story).font(.system(size: 20 * unit)).foregroundStyle(.white.opacity(0.80))
                .lineLimit(2).frame(maxWidth: 1_080 * unit, alignment: .leading).fixedSize(horizontal: false, vertical: true)
        }
    }

    private func facts(_ details: IPTVDetails, group: String) -> String {
        let parts = [TitleFacts.year(details.year), TitleFacts.duration(details.duration),
                     TitleFacts.genres(details.genre, limit: 3).joined(separator: ", ")].compactMap { $0 }.filter { !$0.isEmpty }
        return parts.isEmpty ? group : parts.joined(separator: "  ·  ")
    }
}
#endif
