import SwiftUI

#if os(macOS) || os(tvOS)

#if os(macOS) && FLUX_CATALOG_UI_TESTING
private struct GuideKeyTraceKey: EnvironmentKey {
    static let defaultValue: ((String) -> Void)? = nil
}
extension EnvironmentValues {
    var guideKeyTrace: ((String) -> Void)? {
        get { self[GuideKeyTraceKey.self] }
        set { self[GuideKeyTraceKey.self] = newValue }
    }
}
#endif

struct ProgrammeGuideRequest: Identifiable {
    let id = UUID()
    /// The channels on screen, or all of them. They are read as the guide is drawn: the list may
    /// come again while it is open.
    let listed: Bool
    let initial: IPTVItem?
}

/// Bridges focus and keyboard commands between `FluxScreen` (column/player) and
/// the single `ProgrammeGuideView` component.
@MainActor @Observable final class ProgrammeGuideController {
    var active = false
    #if os(tvOS)
    var searching = false
    #endif
    var enterNonce = 0
    /// The channel asked for, which goes before the one that the guide was on.
    @ObservationIgnored private var asked: String?
    @ObservationIgnored var actionHandler: ((RemoteAction) -> Bool)?
    #if os(macOS)
    @ObservationIgnored var returningDirection: ((RemoteAction) -> Bool)?
    #endif

    func enterGrid(on channel: String? = nil) {
        asked = channel
        active = true
        enterNonce += 1
    }
    func takeAsked() -> String? {
        defer { asked = nil }
        return asked
    }

    func leave() {
        active = false
    }

    func handle(_ action: RemoteAction) -> Bool {
        actionHandler?(action) ?? false
    }
}

/// Non-reactive viewport tracking so scrolling through 24 665 rows never
/// invalidates SwiftUI's body on every row appear/disappear event.
@MainActor private final class GuideViewportState {
    var visibleIndices: Set<Int> = []
    var fetchTask: Task<Void, Never>?
    /// The last claim of the focus: an older one stops claiming again.
    var focusClaim = 0
    /// The remote has moved since the guide was entered: programmes that
    /// arrive from then on no longer choose the selection nor the time.
    var remoteMoved = false
    /// The remote travels the column of the programmes: a channel without any
    /// is crossed, and the next one is taken at the same time of the day.
    var followsProgrammes = false
    /// The days found last in the programmes of the rows that show.
    var days: (key: DaysKey, found: Set<Int>)?
    struct DaysKey: Equatable {
        let channels: [String]
        let revision: Int
        let today: Date
    }
}

/// Fine-grained selection state for macOS keyboard navigation inside a
/// `FluxStable` timetable so moving across 24 665 rows only redraws the two
/// affected cells instead of re-diffing the `LazyVStack`.
@MainActor @Observable private final class GuideSelectionKey {
    var selectedKey: String?
}

/// Evaluates focus locally inside each timetable cell so moving across
/// 24 665 rows never invalidates or re-diffs the `LazyVStack`.
private struct GuideCellFocus<Content: View>: View {
    let key: String
    let selection: GuideSelectionKey
    @ViewBuilder let content: (Bool) -> Content
    @Environment(\.isFocused) private var isFocused

    var body: some View {
        #if os(tvOS)
        content(isFocused)
        #else
        content(selection.selectedKey == key)
        #endif
    }
}

struct GuideChannelLogo: View {
    let name: String
    let url: URL?
    let width: CGFloat
    let height: CGFloat

    private var initials: String {
        let words = name.split(whereSeparator: { $0.isWhitespace })
        if words.count == 1 { return String(words[0].prefix(2)).uppercased() }
        return words.prefix(2).compactMap { $0.first }.map(String.init).joined().uppercased()
    }

    var body: some View {
        ArtworkView(url: url, fit: true, size: .logo) {
            if initials.isEmpty {
                Image(systemName: "tv")
            } else {
                Text(verbatim: initials)
                    .font(.system(size: min(height * 0.44, width * 0.30), weight: .bold, design: .rounded))
                    .minimumScaleFactor(0.65).lineLimit(1)
            }
        }
        .foregroundStyle(.white.opacity(0.92))
        .padding(min(height, width) * 0.10)
        .frame(width: width, height: height)
        .background(.white.opacity(0.09),
                    in: RoundedRectangle(cornerRadius: height * 0.22, style: .continuous))
        .accessibilityHidden(true)
    }
}

/// Unified TV Programme Guide shared by the TV room (embedded beside the desk
/// column) and the live player (overlay over the dimmed video). Uses the app's
/// glass/themed panels, Desk typography, theme accent and `FluxSelection` frame
/// with no system Menu or tvOS white focus platter.
struct ProgrammeGuideView: View {
    enum Mode { case embedded, playerOverlay }

    @EnvironmentObject private var library: IPTVLibrary
    @Environment(\.calendar) private var calendar
    @Environment(\.locale) private var locale
    @Environment(\.fluxScreenAccent) private var themeAccent

    /// What the library tells of its programmes.
    @ObservedObject var progress: GuideProgress
    let channels: CatalogSlice
    let initial: IPTVItem?
    var startsOnChannel = false
    var mode: Mode = .embedded
    var filterTitle: String? = nil
    var sliceToken: String = ""
    /// The list that these channels come from: it may come again behind the guide.
    var listRevision: UUID? = nil
    var controller: ProgrammeGuideController? = nil
    var deskMap: DeskMapModel? = nil
    var onExitToColumn: (() -> Void)? = nil
    #if os(macOS) && FLUX_CATALOG_UI_TESTING
    @Environment(\.guideKeyTrace) private var fixtureKeyTrace
    #endif
    let watch: (IPTVItem) -> Void
    let close: () -> Void

    private struct Listing: Hashable, Sendable {
        let channel: IPTVItem
        let programme: EPGProgramme?

        var selectionKey: String {
            "\(channel.id)|\(programme?.id ?? "")"
        }
    }

    private struct SearchEntry: Sendable {
        let listing: Listing
        let text: String
    }

    private enum Target: Hashable {
        case listing(Listing)
        case day(Int)
        case now, earlier, later, close, retry
        case detailWatch, detailReplay, detailBack, search
    }

    @State private var windowStart = Self.halfHour(containing: Date(), calendar: .current)
    @State private var anchorWindowStart = Self.halfHour(containing: Date(), calendar: .current)
    @State private var highlighted: Listing?
    private struct ArchiveWindow: Equatable {
        var channel: IPTVItem?
        var revision: Int
        var today: Date
    }

    @State private var pastGuideDays: Set<Int> = []
    @State private var searchingGuide = false
    @State private var guideQuery = ""
    @State private var searchSnapshot: [SearchEntry] = []
    @State private var searchMatches: [Listing] = []
    @State private var searchChannelCount = 0
    @State private var searchSelection: Listing?
    @State private var replayAvailable = false
    @State private var detail: Listing?
    @State private var returnToListing: Listing?
    @FocusState private var focus: Target?
    #if os(macOS)
    @Environment(\.accessibilityVoiceOverEnabled) private var voiceOverEnabled
    // Native focus can lag behind several physical keys. The first element is
    // the responder at dispatch and the last is the requested destination.
    @State private var keyboardFocusPath: [Target] = []
    #endif
    @State private var cursorTime = Date()
    @State private var viewport = GuideViewportState()
    @State private var selectionKey = GuideSelectionKey()
    @State private var rowWindowStart = 0
    @State private var windowEdgePreferLast = false

    private static let span: TimeInterval = 2 * 60 * 60
    /// Caps the live `LazyVStack` to a sliding window of 80 rows so 24 665-channel
    /// playlists never force tvOS `FocusState` to scan tens of thousands of rows.
    private static let rowWindowSize = 80
    private var rowWindowRange: Range<Int> {
        let total = channels.items.count
        guard total > Self.rowWindowSize else { return 0..<total }
        let start = max(0, min(rowWindowStart, total - Self.rowWindowSize))
        return start..<min(total, start + Self.rowWindowSize)
    }
    private var windowEnd: Date { windowStart.addingTimeInterval(Self.span) }
    private var lineHeight: CGFloat { Desk.tv(64) }
    private var channelWidth: CGFloat { Desk.tv(228) }
    private var panelRadius: CGFloat { Desk.pt(25) }

    /// Whether the guide owns the keyboard/remote selection right now.
    private var isActive: Bool {
        if mode == .playerOverlay { return true }
        return controller?.active ?? true
    }

    private static func halfHour(containing date: Date, calendar: Calendar) -> Date {
        let hour = calendar.dateInterval(of: .hour, for: date)?.start ?? date
        return hour.addingTimeInterval(calendar.component(.minute, from: date) >= 30 ? 1800 : 0)
    }

    private func time(_ date: Date) -> String {
        date.formatted(Date.FormatStyle(date: .omitted, time: .shortened, locale: locale, calendar: calendar))
    }

    private func dayLabel(_ date: Date) -> String {
        if calendar.isDateInToday(date) { return InterfaceLanguage.text("Aujourd’hui") }
        if calendar.isDateInTomorrow(date) { return InterfaceLanguage.text("Demain") }
        let formatted = date.formatted(Date.FormatStyle(locale: locale, calendar: calendar).weekday(.wide))
        return formatted.prefix(1).uppercased(with: locale) + formatted.dropFirst()
    }

    private func detailDayLabel(_ date: Date) -> String {
        if calendar.isDateInToday(date) { return InterfaceLanguage.text("Aujourd’hui") }
        if calendar.isDateInTomorrow(date) { return InterfaceLanguage.text("Demain") }
        let formatted = date.formatted(Date.FormatStyle(locale: locale, calendar: calendar).weekday(.wide).day().month(.wide))
        return formatted.prefix(1).uppercased(with: locale) + formatted.dropFirst()
    }

    private var selectedDayOffset: Int {
        let today = calendar.startOfDay(for: Date())
        let shown = calendar.startOfDay(for: windowStart)
        return calendar.dateComponents([.day], from: today, to: shown).day ?? 0
    }

    /// Computes available day pills strictly from the small visible/highlighted
    /// sample so 24 665 channels never cause an O(N) scan.
    private var dayOffsets: [Int] {
        var days: Set<Int> = [0]
        let now = Date()
        let todayStart = calendar.startOfDay(for: now)
        let horizonEnd = calendar.date(byAdding: .day, value: 7, to: todayStart) ?? todayStart.addingTimeInterval(7 * 86400)
        var sample: [IPTVItem] = []
        if let heldChannel { sample.append(heldChannel) }
        for index in viewport.visibleIndices.sorted().prefix(16) where channels.items.indices.contains(index) {
            let item = channels.items[index]
            if !sample.contains(where: { $0.id == item.id }) { sample.append(item) }
        }
        if sample.isEmpty {
            sample.append(contentsOf: channels.items.prefix(8))
        }
        // Read again when other rows show, or when programmes came: a press
        // of the remote went through a thousand of them each time.
        let key = GuideViewportState.DaysKey(channels: sample.map(\.id), revision: library.guideRevision, today: todayStart)
        if viewport.days?.key != key {
            var found: Set<Int> = []
            for channel in sample {
                for show in library.programmes(for: channel, from: todayStart, before: horizonEnd, limit: 64) {
                    let offset = calendar.dateComponents([.day], from: todayStart, to: calendar.startOfDay(for: show.start)).day ?? 0
                    if (0...6).contains(offset) { found.insert(offset) }
                }
            }
            viewport.days = (key, found)
        }
        let found = viewport.days?.found ?? []
        days.formUnion(found)
        if !found.contains(where: { $0 > 0 }) && (library.guideStatus == .ready || library.isGuideOnDemand) {
            days.insert(1)
        }
        days.formUnion(pastGuideDays)
        if (-90...6).contains(selectedDayOffset) {
            days.insert(selectedDayOffset)
        }
        #if os(tvOS)
        // The visible EPG sample may change while the user is comparing dates.
        // Keep the focused pill alive until the remote leaves it.
        if case let .day(offset) = focus { days.insert(offset) }
        #endif
        return days.sorted()
    }

    private var channelCountText: String {
        let count = channels.items.count
        let unit = InterfaceLanguage.text(count == 1 ? "chaîne" : "chaînes")
        return "\(count.formatted()) \(unit)"
    }

    private var headerSubtitle: String {
        var parts: [String] = []
        if let filterTitle, !filterTitle.isEmpty { parts.append(InterfaceLanguage.text(filterTitle)) }
        parts.append(dayLabel(windowStart))
        parts.append(channelCountText)
        return parts.joined(separator: " · ")
    }

    var body: some View {
        let _ = (controller?.actionHandler = { action in handleAction(action) })
        #if os(macOS)
        let _ = (controller?.returningDirection = { direction in
            guard returnToListing != nil, detail == nil, isActive, !searchingGuide else { return false }
            #if FLUX_CATALOG_UI_TESTING
            fixtureKeyTrace?("window \(direction) while restoring")
            #endif
            return handleAction(direction)
        })
        #endif
        guidePresentation
            .task(id: archiveWindow) { await updateArchiveDays() }
            .task(id: library.selectedSourceID) { await library.monitorGuide() }
    }

    private var guideLayout: some View {
        VStack(alignment: .leading, spacing: Desk.pt(8)) {
            headerBand
            ZStack(alignment: .top) {
                VStack(alignment: .leading, spacing: Desk.tv(10)) {
                    dayAndTimeBar
                    if channels.items.isEmpty {
                        emptyChannelsView
                    } else {
                        if showsGlobalStatus {
                            sourceStatus
                        }
                        TimelineView(.everyMinute) { clock in
                            VStack(alignment: .leading, spacing: Desk.tv(8)) {
                                timetable(now: clock.date)
                                Divider().overlay(.white.opacity(0.09))
                                previewBar(now: clock.date)
                            }
                        }
                    }
                }
                .padding(.horizontal, Desk.tv(18)).padding(.vertical, Desk.tv(14))
                .opacity(detail == nil ? 1 : 0.22)
                .disabled(detail != nil)
                .allowsHitTesting(detail == nil)
                .accessibilityHidden(detail != nil)

                if let detail {
                    Color.black.opacity(0.32)
                        .allowsHitTesting(true)
                        #if os(macOS)
                        .onTapGesture { leaveDetail() }
                        #endif
                        .accessibilityHidden(true)
                    detailView(detail)
                        .padding(.horizontal, Desk.tv(26))
                        .padding(.top, Desk.tv(26))
                        .transition(.opacity)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .clipShape(RoundedRectangle(cornerRadius: panelRadius, style: .continuous))
            .fluxWindow(radius: panelRadius)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("live-programme-guide")
        #if os(macOS)
        .foregroundStyle(Color.white)
        .environment(\.colorScheme, .dark)
        #endif
    }

    private var guideNavigation: some View {
        guideLayout
        #if os(tvOS)
        .onExitCommand(perform: controller == nil ? {
            if detail != nil { leaveDetail() } else { close() }
        } : nil)
        // FluxScreen owns the physical key (including long presses) when embedded
        // or over the player. A standalone guide has no parent to dispatch it.
        .onPlayPauseCommand(perform: controller == nil ? {
            FluxPointerState.shared.playPause { _ = handleAction(.playPause) }
        } : nil)
        #endif
        .onAppear {
            syncSelectionKey()
            if channels.items.isEmpty {
                if mode == .playerOverlay { focus = .close }
            }
        }
        #if os(macOS)
        .onChange(of: highlighted) { _, _ in syncSelectionKey() }
        .onChange(of: isActive) { _, active in
            if !active { keyboardFocusPath.removeAll() }
            syncSelectionKey()
        }
        .onKeyPress(.tab) { keyboardFocusPath.removeAll(); return .ignored }
        #endif
        .onDisappear {
            viewport.fetchTask?.cancel()
            viewport.fetchTask = nil
            controller?.actionHandler = nil
            #if os(tvOS)
            controller?.searching = false
            #endif
            #if os(macOS)
            controller?.returningDirection = nil
            #endif
        }
        #if os(tvOS)
        .onChange(of: searchingGuide) { _, active in controller?.searching = active }
        #endif
        .onChange(of: focus) { old, target in
            #if os(macOS) && FLUX_CATALOG_UI_TESTING
            fixtureKeyTrace?("focus \(focusLabel(old)) → \(focusLabel(target))")
            #endif
            #if os(macOS)
            defer { syncSelectionKey() }
            guard acceptsNativeFocus(target) else { return }
            #endif
            if target != nil, mode == .embedded, controller?.active == false {
                controller?.active = true
            }
            if detail == nil, case let .listing(value) = target {
                if let returning = returnToListing {
                    guard value == returning else { return }
                    returnToListing = nil
                }
                #if os(tvOS)
                // UIKit can move directly from the horizontal day strip to
                // the nearest *visible* row before onMoveCommand is called.
                if let old, isToolbarTarget(old), let held = highlighted, held != value,
                   isActive, !UIAccessibility.isVoiceOverRunning {
                    claimFocus(.listing(held))
                    return
                }
                #endif
                highlighted = value
            }
        }
        .onChange(of: controller?.enterNonce ?? 0) { _, _ in
            guard mode == .embedded else { return }
            enterInitialFocus(now: Date())
        }
        .onChange(of: sliceToken) { _, _ in
            handleChannelsChanged()
        }
        .onChange(of: listRevision) { _, _ in channelsRenewed() }
        #if os(macOS)
        .onKeyPress(keys: [.leftArrow, .rightArrow, .upArrow, .downArrow, .return, .space, .escape], phases: [.down, .repeat]) { press in
            // Only handle directly when running standalone (e.g. Mac fixture host without FluxScreen controller).
            guard controller == nil else { return .ignored }
            let action: RemoteAction
            switch press.key {
            case .leftArrow: action = .left
            case .rightArrow: action = .right
            case .upArrow: action = .up
            case .downArrow: action = .down
            case .return: action = .select
            case .space: action = .playPause
            case .escape: action = .back
            default: return .ignored
            }
            if press.phase == .repeat && (action == .select || action == .playPause || action == .back) {
                return .handled
            }
            #if FLUX_CATALOG_UI_TESTING
            fixtureKeyTrace?("onKeyPress \(action) from \(focusLabel(focus))")
            #endif
            return handleAction(action) ? .handled : .ignored
        }
        #endif
    }

    #if os(macOS) && FLUX_CATALOG_UI_TESTING
    private func focusLabel(_ target: Target?) -> String {
        if case let .listing(listing) = target { return listing.programme?.title ?? "channel" }
        return target.map { String(describing: $0) } ?? "none"
    }
    #endif

    private var guidePresentation: some View {
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        let title: String = detail?.programme?.title ?? highlighted?.programme?.title ?? ""
        let probe = CatalogDetailControlFrameProbe(identifier: "guide-view-" + title, selected: detail != nil,
            spokenText: "focus=\(focusLabel(focus)), restoring=\(returnToListing?.programme?.title ?? "none")")
        let navigation = guideNavigation.background { probe.allowsHitTesting(false) }
        #else
        let navigation = guideNavigation
        #endif
        return navigation
        .task(id: returnToListing) {
            guard let listing = returnToListing else { return }
            await Task.yield()
            // A key received while the grid was becoming enabled may
            // already have moved to another programme.
            guard !Task.isCancelled, returnToListing == listing, detail == nil else { return }
            #if os(macOS) && FLUX_CATALOG_UI_TESTING
            fixtureKeyTrace?("restore \(focusLabel(.listing(listing)))")
            #endif
            claimFocus(.listing(listing))
            #if os(tvOS)
            // The Siri Remote then navigates directly from the focused cell.
            returnToListing = nil
            #endif
        }
        .fluxSheet(isPresented: $searchingGuide, onDismiss: {
            searchSnapshot = []; searchMatches = []
            // Found in what the guide had when it was asked: the programme may have gone since.
            if let selected = searchSelection, channels.item(id: selected.channel.id) == selected.channel, let now = present(selected) {
                searchSelection = nil
                openDetail(now)
            } else { searchSelection = nil; focus = .search }
        }) { programmeSearch }
        .onChange(of: library.selectedSourceID) { _, _ in
            searchSelection = nil; searchingGuide = false
        }
        .onChange(of: library.personalSession) { _, _ in
            searchSelection = nil
            searchingGuide = false
            searchSnapshot = []; searchMatches = []; detail = nil
        }
    }

    /// The channel that the guide is on, as the list now has it.
    private var heldChannel: IPTVItem? { (highlighted?.channel ?? initial).flatMap { channels.item(id: $0.id) } }

    private var archiveWindow: ArchiveWindow {
        ArchiveWindow(channel: heldChannel ?? channels.items.first,
                      revision: library.guideRevision, today: calendar.startOfDay(for: Date()))
    }

    private func updateArchiveDays() async {
        guard let channel = heldChannel ?? channels.items.first, let days = channel.catchup?.days, days > 0 else {
            if !pastGuideDays.isEmpty { pastGuideDays = [] }
            return
        }
        let today = calendar.startOfDay(for: Date())
        var known = Set<Int>()
        for n in 1...min(90, days) {
            if n.isMultiple(of: 8) { await Task.yield(); if Task.isCancelled { return } }
            guard let start = calendar.date(byAdding: .day, value: -n, to: today),
                  let end = calendar.date(byAdding: .day, value: 1, to: start) else { continue }
            if !library.programmes(for: channel, from: start, before: end, limit: 1).isEmpty { known.insert(-n) }
        }
        if !Task.isCancelled, pastGuideDays != known { pastGuideDays = known }
    }

    private var showsGlobalStatus: Bool {
        switch library.guideStatus {
        case .ready: return false
        case .loading: return !library.isGuideOnDemand
        case .failed, .unavailable: return true
        }
    }

    private var activeListing: Listing? {
        if case let .listing(listing) = navigationFocus { return listing }
        return navigationFocus == nil ? highlighted : nil
    }

    // MARK: - Header & Controls

    private var headerBand: some View {
        HStack(alignment: .center, spacing: Desk.pt(12)) {
            if mode == .playerOverlay {
                DeskHeaderButton(symbol: "chevron.backward", title: InterfaceLanguage.text("Retour"),
                                 identifier: "guide-close", focused: isActive && focus == .close, action: close)
                    .guideFocus($focus, equals: .close)
                    .guideMove { moveInToolbar(from: .close, key: $0) }
            }
            VStack(alignment: .leading, spacing: Desk.tv(3)) {
                Text(InterfaceLanguage.text("Guide TV"))
                    .font(LiveTVScopeLabel.font(27, .title2, .bold))
                    .lineLimit(1)
                    .shadow(color: .black.opacity(0.5), radius: Desk.pt(6), y: 1)
                    .accessibilityAddTraits(.isHeader)
                Text(headerSubtitle)
                    .font(LiveTVScopeLabel.font(17, .caption))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .shadow(color: .black.opacity(0.5), radius: Desk.pt(4), y: 1)
            }
            Spacer(minLength: Desk.tv(12))
            Button(action: startProgrammeSearch) {
                GuideIconPill(symbol: "magnifyingglass", focused: isActive && focus == .search)
                    .signName(Text("Rechercher un programme"), id: "guide-search", chosen: isActive && focus == .search)
            }
            .buttonStyle(FluxBareButtonStyle())
            .focusEffectDisabled()
            .guideFocus($focus, equals: .search)
            .guideMove { moveInToolbar(from: .search, key: $0) }
            .accessibilityLabel("Rechercher un programme")
            .accessibilityIdentifier("guide-search")
            if mode == .playerOverlay, let channel = initial {
                Text(channel.name)
                    .font(Desk.font(.callout, .medium))
                    .foregroundStyle(themeAccent)
                    .lineLimit(1)
            }
            #if os(tvOS)
            guideZoneMap
            #endif
        }
        #if os(tvOS)
        .padding(.leading, Desk.pt(DeskTopBandFit.edge))
        #else
        .padding(.horizontal, Desk.pt(DeskTopBandFit.edge))
        #endif
    }

    #if os(tvOS)
    private var guideZoneMap: some View {
        let inDays = navigationFocus.map(isToolbarTarget) ?? false
        let map = DeskMapModel(parts: deskMap?.parts ?? [.top, .content],
                               active: isActive ? (inDays ? .top : .content) : deskMap?.active,
                               dock: deskMap?.dock ?? .bottom)
        return DeskMiniMap(model: map, canChangeZone: !channels.items.isEmpty)
            .equatable()
            .accessibilityValue(InterfaceLanguage.text(inDays ? "Jours" : "Grille"))
            .padding(.leading, Desk.pt(8))
            .allowsHitTesting(false)
    }

    private var selectedDayTarget: Target {
        .day(dayOffsets.contains(selectedDayOffset) ? selectedDayOffset : 0)
    }

    private func changeZone() {
        guard isActive, !channels.items.isEmpty else { return }
        viewport.remoteMoved = true
        if detail != nil {
            leaveDetail()
        } else if let target = navigationFocus, isToolbarTarget(target) {
            returnToGrid()
        } else {
            returnToListing = nil
            claimFocus(selectedDayTarget)
        }
    }

    private func returnToGrid() {
        viewport.remoteMoved = true
        guard let channel = heldChannel ?? channels.items.first,
              let index = channels.index(of: channel.id) else { return }
        ensureRowWindowCovers(index)
        let follow = highlighted?.programme != nil || viewport.followsProgrammes
        let listing = Listing(channel: channel, programme: follow ? programme(on: channel, at: cursorTime) : nil)
        highlighted = listing
        claimFocus(.listing(listing))
    }
    #endif

    private func startProgrammeSearch() {
        searchSelection = nil
        guideQuery = ""
        searchMatches = []
        let indices = rowWindowRange
        searchChannelCount = indices.count
        searchSnapshot = indices.flatMap { index in
            let channel = channels.items[index]
            return library.programmes(for: channel, from: windowStart, before: windowEnd, limit: 128).map { show in
                let text = [show.title, show.subtitle, show.summary, show.category, channel.name].compactMap { $0 }.joined(separator: " ")
                return SearchEntry(listing: Listing(channel: channel, programme: show), text: String(decoding: CatalogSearch.fold(text), as: UTF8.self))
            }
        }
        searchingGuide = true
    }

    private var programmeSearch: some View {
        VStack(alignment: .leading, spacing: Desk.tv(12)) {
            Text("Rechercher un programme").font(Desk.font(.title2, .bold))
            Text(verbatim: windowStart.formatted(date: .abbreviated, time: .shortened) + " – " + windowEnd.formatted(date: .abbreviated, time: .shortened))
            Text("Guide partiel · \(searchChannelCount) chaînes de cette page, programmes déjà chargés.")
                .font(Desk.font(.caption))
            TextField("Titre, chaîne ou résumé", text: $guideQuery)
                .accessibilityIdentifier("guide-search-query")
            if searchMatches.isEmpty, !guideQuery.isEmpty { Text("Aucun programme trouvé") }
            ScrollView {
                LazyVStack(alignment: .leading) {
                    ForEach(searchMatches.prefix(100), id: \.selectionKey) { listing in
                        if let show = listing.programme {
                            Button {
                                searchSelection = listing
                                searchingGuide = false
                            } label: {
                                VStack(alignment: .leading) {
                                    Text(verbatim: show.title)
                                    Text(verbatim: listing.channel.name + " · " + time(show.start)).font(Desk.font(.caption))
                                }
                            }.deskKey(framed: true)
                        }
                    }
                    if searchMatches.count > 100 { Text("Affinez la recherche pour voir d’autres programmes.") }
                }
            }
            Button { searchingGuide = false } label: {
                Label("Retour au guide", systemImage: "chevron.backward")
            }.deskKey()
        }
        .padding(Desk.tv(24))
        .fluxWindow(radius: Desk.tv(26))
        .task(id: guideQuery) {
            let terms = String(decoding: CatalogSearch.fold(guideQuery), as: UTF8.self).split(separator: " ").map(String.init)
            searchMatches = []
            guard !terms.isEmpty else { return }
            do { try await Task.sleep(nanoseconds: 120_000_000) } catch { return }
            var matches: [Listing] = []
            for (index, entry) in searchSnapshot.enumerated() {
                if index.isMultiple(of: 64) { await Task.yield(); if Task.isCancelled { return } }
                if terms.allSatisfy(entry.text.contains) {
                    matches.append(entry.listing)
                    if matches.count == 101 { break }
                }
            }
            if !Task.isCancelled { searchMatches = matches }
        }
    }

    private var dayAndTimeBar: some View {
        let offsets = dayOffsets
        let currentDay = selectedDayOffset
        return HStack(spacing: Desk.tv(8)) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: Desk.tv(7)) {
                    ForEach(offsets, id: \.self) { offset in
                        let day = calendar.date(byAdding: .day, value: offset, to: Date()) ?? Date()
                        let selected = offset == currentDay
                        let target = Target.day(offset)
                        Button { chooseDayOffset(offset) } label: {
                            GuidePillLabel(title: dayLabel(day), selected: selected,
                                           focused: isActive && focus == target, accent: themeAccent)
                        }
                        .buttonStyle(FluxBareButtonStyle())
                        .focusEffectDisabled()
                        .guideFocus($focus, equals: target)
                        .guideMove { moveInToolbar(from: target, key: $0) }
                        .accessibilityIdentifier("guide-day-\(offset)")
                        .accessibilityAddTraits(selected ? .isSelected : [])
                    }
                }
                .padding(.vertical, Desk.tv(2))
            }
            Spacer(minLength: Desk.tv(8))
            HStack(spacing: Desk.tv(7)) {
                Button(action: showNow) {
                    GuideIconPill(symbol: "clock", focused: isActive && focus == .now, selected: isShowingNow, accent: themeAccent)
                        .signName(Text(verbatim: InterfaceLanguage.text("Maintenant")), id: "guide-now", chosen: isActive && focus == .now)
                }
                .buttonStyle(FluxBareButtonStyle())
                .focusEffectDisabled()
                .guideFocus($focus, equals: .now)
                .guideMove { moveInToolbar(from: .now, key: $0) }
                .accessibilityIdentifier("guide-now")
                Button { shiftWindow(by: -Self.span) } label: {
                    GuideIconPill(symbol: "chevron.left", focused: isActive && focus == .earlier)
                }
                .buttonStyle(FluxBareButtonStyle())
                .focusEffectDisabled()
                .guideFocus($focus, equals: .earlier)
                .guideMove { moveInToolbar(from: .earlier, key: $0) }
                .accessibilityLabel("Plus tôt")
                .accessibilityIdentifier("guide-earlier")

                Button { shiftWindow(by: Self.span) } label: {
                    GuideIconPill(symbol: "chevron.right", focused: isActive && focus == .later)
                }
                .buttonStyle(FluxBareButtonStyle())
                .focusEffectDisabled()
                .guideFocus($focus, equals: .later)
                .guideMove { moveInToolbar(from: .later, key: $0) }
                .accessibilityLabel("Plus tard")
                .accessibilityIdentifier("guide-later")
            }
        }
    }

    private var isShowingNow: Bool {
        let now = Date()
        return windowStart <= now && now < windowEnd
    }

    private var toolbarTargets: [Target] {
        var items: [Target] = []
        if mode == .playerOverlay { items.append(.close) }
        items.append(contentsOf: dayOffsets.map { .day($0) })
        items.append(.now)
        #if os(macOS)
        items.append(.search)
        #endif
        items.append(.earlier)
        items.append(.later)
        #if os(tvOS)
        items.append(.search)
        #endif
        if library.guideStatus == .failed { items.append(.retry) }
        return items
    }

    private func showNow() {
        let now = Date()
        cursorTime = now
        let base = Self.halfHour(containing: now, calendar: calendar)
        anchorWindowStart = calendar.startOfDay(for: now)
        windowEdgePreferLast = false
        windowStart = base
        guard let channel = highlighted?.channel ?? initial ?? channels.items.first else { return }
        let listing = Listing(channel: channel, programme: programme(on: channel, at: now))
        highlighted = listing
        focus = .listing(listing)
    }

    private func chooseDayOffset(_ offset: Int) {
        #if os(tvOS)
        viewport.remoteMoved = true
        let delta = offset - selectedDayOffset
        if delta != 0, let start = calendar.date(byAdding: .day, value: delta, to: windowStart) {
            // Keep the selected time of day, including when a day has 23 or 25 hours.
            let position = max(0, min(cursorTime.timeIntervalSince(windowStart), Self.span - 1))
            windowEdgePreferLast = false
            windowStart = start
            anchorWindowStart = calendar.startOfDay(for: start)
            cursorTime = start.addingTimeInterval(position)
        }
        returnToGrid()
        #else
        let now = Date()
        if offset == 0 {
            let base = Self.halfHour(containing: now, calendar: calendar)
            anchorWindowStart = calendar.startOfDay(for: now)
            windowEdgePreferLast = false
            windowStart = base
            cursorTime = now
            return
        }
        guard let date = calendar.date(byAdding: .day, value: offset, to: now) else { return }
        let targetStart = calendar.date(bySettingHour: calendar.component(.hour, from: windowStart),
                                        minute: calendar.component(.minute, from: windowStart),
                                        second: 0, of: date) ?? calendar.startOfDay(for: date)
        anchorWindowStart = calendar.startOfDay(for: date)
        windowEdgePreferLast = false
        windowStart = targetStart
        cursorTime = targetStart
        #endif
    }

    private func shiftWindow(by delta: TimeInterval, preferLast: Bool = false) {
        windowEdgePreferLast = preferLast
        windowStart = windowStart.addingTimeInterval(delta)
    }

    @ViewBuilder private var sourceStatus: some View {
        HStack(spacing: Desk.tv(10)) {
            if library.guideStatus == .loading {
                ProgressView().controlSize(.small)
                Text("Chargement du guide…")
            } else {
                Image(systemName: "calendar")
                Text(library.guideStatus == .failed ? "Le guide est momentanément indisponible."
                     : "Aucun guide fourni pour cette source.")
                if library.guideStatus == .failed {
                    Button { Task { await library.loadGuide(force: true) } } label: {
                        GuideIconPill(symbol: "arrow.clockwise", focused: isActive && focus == .retry)
                            .signName(Text(verbatim: InterfaceLanguage.text("Réessayer")), id: "guide-retry", chosen: isActive && focus == .retry)
                    }
                    .buttonStyle(FluxBareButtonStyle())
                    .focusEffectDisabled()
                    .guideFocus($focus, equals: .retry)
                    .guideMove { moveInToolbar(from: .retry, key: $0) }
                }
            }
        }
        .font(Desk.font(.caption))
        .foregroundStyle(.secondary)
    }

    private var emptyChannelsView: some View {
        VStack(spacing: Desk.pt(12)) {
            Image(systemName: "tv").font(Desk.system(40, .light)).foregroundStyle(themeAccent)
            Text("Aucune chaîne dans cette sélection.").font(Desk.font(.headline))
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    // MARK: - Timetable

    private struct TimetableKey: Equatable {
        let sliceToken: String
        let listRevision: UUID?
        let channelCount: Int
        let rowStart: Int
        let rowEnd: Int
        let windowStart: Date
        let guideRevision: Int
        let guideStatus: EPGGuideStatus
        let minuteBucket: Int
        let favoriteCount: Int
        let accent: Color
        let active: Bool
    }

    /// What a row is drawn from: the answer of a channel draws its own row.
    private struct RowKey: Equatable {
        let channel: IPTVItem
        let programmes: [EPGProgramme]
        /// What stands for the programmes of a channel that has none.
        let missing: String?
        let favorite: Bool
        let windowStart: Date
        let minute: Int
        let accent: Color
        /// A move goes to the next channel of the list that the row was drawn from.
        let sliceToken: String
        let listRevision: UUID?
    }

    private func timetable(now: Date) -> some View {
        let rows = rowWindowRange
        let minute = Int(now.timeIntervalSinceReferenceDate / 60)
        let listKey = TimetableKey(
            sliceToken: sliceToken,
            listRevision: listRevision,
            channelCount: channels.items.count,
            rowStart: rows.lowerBound,
            rowEnd: rows.upperBound,
            windowStart: windowStart,
            guideRevision: library.guideRevision,
            guideStatus: library.guideStatus,
            minuteBucket: minute,
            favoriteCount: library.presets.lists(for: .live).compactMap { library.favoriteCount($0) }.reduce(0, +),
            accent: themeAccent,
            active: isActive
        )
        return VStack(alignment: .leading, spacing: Desk.tv(6)) {
            HStack(spacing: Desk.tv(10)) {
                Text(InterfaceLanguage.text("Chaînes"))
                    .font(Desk.font(.caption, .semibold))
                    .foregroundStyle(.secondary)
                    .frame(width: channelWidth, alignment: .leading)
                HStack(spacing: 0) {
                    ForEach(0..<4, id: \.self) { tick in
                        Text(time(windowStart.addingTimeInterval(Double(tick) * 1800)))
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .monospacedDigit()
                .font(Desk.font(.caption, .semibold))
                .foregroundStyle(.secondary)
                .padding(.bottom, Desk.tv(5))
                .overlay(alignment: .bottomLeading) {
                    if windowStart <= now && now < windowEnd {
                        GeometryReader { axis in
                            let progress = max(0, min(1, now.timeIntervalSince(windowStart) / Self.span))
                            let x = axis.size.width * progress
                            ZStack(alignment: .leading) {
                                Capsule()
                                    .fill(themeAccent.opacity(0.45))
                                    .frame(width: max(Desk.tv(3), x), height: Desk.tv(2.5))
                                Circle()
                                    .fill(themeAccent)
                                    .frame(width: Desk.tv(7), height: Desk.tv(7))
                                    .offset(x: max(0, min(axis.size.width - Desk.tv(7), x - Desk.tv(3.5))))
                            }
                            .frame(maxHeight: .infinity, alignment: .center)
                        }
                        .frame(height: Desk.tv(7))
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                    }
                }
            }
            Divider().overlay(.white.opacity(0.08))
            ScrollViewReader { reader in
                FluxStable(listKey) {
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: Desk.tv(5)) {
                            ForEach(rows, id: \.self) { index in
                                let channel = channels.items[index]
                                let programmes = visibleProgrammes(channel)
                                // The clock draws again the rows where something is on, and the
                                // one where it has just ended.
                                let onAir = programmes.contains { $0.start <= now && now < $0.end }
                                let row = RowKey(channel: channel, programmes: programmes,
                                                 missing: programmes.isEmpty ? library.programmesMissing(for: channel) : nil,
                                                 favorite: library.isFavorite(channel), windowStart: windowStart,
                                                 minute: onAir ? minute : 0, accent: themeAccent,
                                                 sliceToken: sliceToken, listRevision: listRevision)
                                FluxStable(row) { channelRow(row, now: now) }.equatable()
                                    .onAppear { channelRowVisibilityChanged(index, visible: true) }
                                    .onDisappear { channelRowVisibilityChanged(index, visible: false) }
                            }
                        }
                        .padding(.vertical, Desk.tv(2))
                    }
                }.equatable()
                .onAppear {
                    enterInitialFocus(now: now, reader: reader)
                }
                .onChange(of: controller?.enterNonce ?? 0) { _, _ in
                    guard mode == .embedded else { return }
                    enterInitialFocus(now: Date(), reader: reader)
                }
                .onChange(of: library.guideStatus) { _, status in
                    if status == .ready, !startsOnChannel, !viewport.remoteMoved, highlighted?.programme == nil,
                       let channel = heldChannel {
                        preferCurrent(on: channel, now: Date(), claimFocus: isActive)
                    }
                }
                .onChange(of: library.guideRevision) { _, _ in
                    programmesRenewed()
                    if !startsOnChannel, !viewport.remoteMoved, highlighted?.programme == nil,
                       let channel = heldChannel,
                       library.currentProgramme(for: channel) != nil {
                        preferCurrent(on: channel, now: Date(), claimFocus: isActive)
                    }
                }
                .onChange(of: highlighted?.channel.id) { _, id in
                    if let id {
                        if let idx = channels.index(of: id), !viewport.visibleIndices.contains(idx) {
                            reader.scrollTo(idx)
                        }
                        scheduleVisibleProgrammesFetch(priority: highlighted?.channel, immediate: true)
                    }
                }
                .onChange(of: windowStart) { _, _ in
                    guard let channel = heldChannel ?? channels.items.first else { return }
                    let shows = visibleProgrammes(channel)
                    let staysOnChannel = highlighted?.programme == nil
                    let chosen: EPGProgramme?
                    if staysOnChannel {
                        chosen = nil
                    } else if windowEdgePreferLast {
                        chosen = shows.last
                    } else {
                        cursorTime = max(windowStart, min(cursorTime, windowEnd.addingTimeInterval(-1)))
                        chosen = programme(on: channel, at: cursorTime)
                    }
                    windowEdgePreferLast = false
                    #if os(tvOS)
                    // A long show on another day must not pull the vertical time
                    // cursor back to the start of the show when switching back.
                    if let chosen, cursorTime < chosen.start || cursorTime >= chosen.end {
                        cursorTime = max(windowStart, chosen.start)
                    }
                    #else
                    if let chosen { cursorTime = max(windowStart, chosen.start) }
                    #endif
                    highlighted = Listing(channel: channel, programme: chosen)
                    if case .listing = navigationFocus {
                        #if os(macOS)
                        keyboardFocusPath.removeAll()
                        #endif
                        focus = highlighted.map(Target.listing)
                    }
                    if let idx = channels.index(of: channel.id), !viewport.visibleIndices.contains(idx) {
                        reader.scrollTo(idx)
                    }
                }
            }
        }
    }

    private func ensureRowWindowCovers(_ index: Int) {
        let total = channels.items.count
        guard total > Self.rowWindowSize else {
            if rowWindowStart != 0 { rowWindowStart = 0 }
            return
        }
        let range = rowWindowRange
        let margin = 12
        let needsShift = index < range.lowerBound + margin && range.lowerBound > 0
            || index >= range.upperBound - margin && range.upperBound < total
            || !range.contains(index)
        if needsShift {
            rowWindowStart = max(0, min(total - Self.rowWindowSize, index - 24))
            viewport.visibleIndices.removeAll()
        }
    }

    private func enterInitialFocus(now: Date, reader: ScrollViewProxy? = nil) {
        viewport.remoteMoved = false
        viewport.followsProgrammes = false
        let asked = controller?.takeAsked().flatMap { channels.item(id: $0) }
        if asked != nil { detail = nil; returnToListing = nil }
        guard let channel = asked ?? heldChannel ?? initial.flatMap({ channels.item(id: $0.id) })
                ?? channels.items.first else { return }
        if let idx = channels.index(of: channel.id) {
            ensureRowWindowCovers(idx)
            if idx > rowWindowRange.lowerBound && !viewport.visibleIndices.contains(idx) {
                reader?.scrollTo(idx, anchor: .center)
            }
        }
        scheduleVisibleProgrammesFetch(priority: channel, immediate: true)
        if let existing = highlighted, existing.channel.id == channel.id {
            if existing.programme == nil && !startsOnChannel, let found = programme(on: channel, at: cursorTime) {
                let updated = Listing(channel: channel, programme: found)
                highlighted = updated
                if isActive { claimFocus(.listing(updated)) }
            } else if isActive {
                claimFocus(.listing(existing))
            }
        } else {
            preferCurrent(on: channel, now: now, claimFocus: isActive)
        }
    }

    private var navigationFocus: Target? {
        #if os(macOS)
        if let requested = keyboardFocusPath.last,
           focus.map({ keyboardFocusPath.contains($0) }) ?? true { return requested }
        #endif
        return focus
    }

    private func moveKeyboardFocus(to target: Target) {
        #if os(macOS)
        if let focus, !keyboardFocusPath.contains(focus) { keyboardFocusPath = [focus] }
        if keyboardFocusPath.last != target { keyboardFocusPath.append(target) }
        #endif
        focus = target
    }

    #if os(macOS)
    private func acceptsNativeFocus(_ target: Target?) -> Bool {
        guard let requested = keyboardFocusPath.last else { return true }
        // Tab and pointer/VoiceOver focus keep their own native destination.
        let externalInput = NSApp.currentEvent.map { event in
            switch event.type {
            case .leftMouseDown, .leftMouseUp, .rightMouseDown, .rightMouseUp: true
            case .keyDown, .keyUp: event.keyCode == 48 // Tab or Shift-Tab
            default: false
            }
        } ?? false
        if target == requested || externalInput || voiceOverEnabled {
            keyboardFocusPath.removeAll()
            return true
        }
        guard let target else { return false }
        if let previous = keyboardFocusPath.firstIndex(of: target) {
            keyboardFocusPath.removeFirst(previous)
            return false
        }
        keyboardFocusPath.removeAll()
        return true
    }
    #endif

    private func claimFocus(_ target: Target) {
        #if os(macOS)
        keyboardFocusPath.removeAll()
        #endif
        focus = target
        #if os(macOS)
        // The cell claimed can be built a frame later by the lazy grid:
        // SwiftUI drops the claim and the header's Back button takes the
        // focus (Mac CI, 13/12: "focus none → close" on opening the guide).
        // Claim again for a few frames, while the focus is nowhere or on
        // Back, no key has asked for another place and no newer claim came.
        viewport.focusClaim &+= 1
        let claim = viewport.focusClaim
        Task { @MainActor in
            for _ in 0..<8 {
                await Task.yield()
                guard isActive, viewport.focusClaim == claim, keyboardFocusPath.isEmpty else { return }
                if focus == target { return }
                guard focus == nil || focus == .close else { return }
                focus = target
                try? await Task.sleep(nanoseconds: 60_000_000)
            }
        }
        #endif
        #if os(tvOS)
        // Claim again for a few frames while the cell is being built, but
        // never against the remote (David, 13/12: « quand on fait haut d'un
        // cran ça retourne en bas d'un cran »): a newer claim or a move of
        // the remote ends this one, and so does a focus that went anywhere
        // but where the focus engine put it when it refused the claim.
        viewport.focusClaim &+= 1
        let claim = viewport.focusClaim
        Task { @MainActor in
            var refusedAt: Target?? = nil
            for _ in 0..<4 {
                await Task.yield()
                guard isActive, viewport.focusClaim == claim else { return }
                if focus == target { return }
                if let refusedAt, focus != nil, focus != refusedAt { return }
                refusedAt = .some(focus)
                focus = target
                try? await Task.sleep(nanoseconds: 60_000_000)
            }
        }
        #endif
    }

    /// The same choice of channels, in a list that came again: the remote stays
    /// where it is, and the programmes of those that show now are asked for.
    private func channelsRenewed() {
        guard let held = highlighted, let index = channels.index(of: held.channel.id) else { handleChannelsChanged(); return }
        ensureRowWindowCovers(index)
        let channel = channels.items[index]
        let listing = renewed(held) ?? Listing(channel: channel, programme: programme(on: channel, at: cursorTime))
        let onGrid = if case .listing = navigationFocus { true } else { false }
        let opened = detail
        detail = opened.flatMap(renewed)
        returnToListing = returnToListing.flatMap(renewed)
        if listing != held { highlighted = listing }
        if isActive, listing != held && onGrid || opened != nil && detail == nil { claimFocus(.listing(listing)) }
        scheduleVisibleProgrammesFetch(priority: channel, immediate: true)
    }
    /// A programme of a list that came again; nil where its channel is gone, or is another one:
    /// what the former one broadcast is not to be seen again on it.
    private func renewed(_ listing: Listing) -> Listing? {
        guard let channel = channels.item(id: listing.channel.id),
              OnDemandChannelGuide.sharesProgrammes(channel, listing.channel) else { return nil }
        return Listing(channel: channel, programme: listing.programme)
    }
    /// A programme as the guide gives it now; nil where its hours changed, or it went. What the
    /// device kept shows first, and its provider may have moved it since.
    private func present(_ listing: Listing) -> Listing? {
        guard let programme = listing.programme else { return listing }
        // Its hours say its place, and its title that it is still the same one there.
        let now = library.programmes(for: listing.channel, from: programme.start, before: programme.end, limit: 16)
            .first { $0.id == programme.id && $0.end == programme.end && $0.title == programme.title }
        return now.map { Listing(channel: listing.channel, programme: $0) }
    }
    /// The programmes came again: one held whose hours changed is no longer held, nor its fiche open.
    private func programmesRenewed() {
        let opened = detail, back = returnToListing
        let openedNow = opened.flatMap(present), backNow = back.flatMap(present)
        if openedNow != opened { detail = openedNow }
        if backNow != back { returnToListing = backNow }
        let closed = opened != nil && openedNow == nil
        guard let held = highlighted, held.programme != nil else {
            if isActive, closed, let held = highlighted { claimFocus(.listing(held)) }
            return
        }
        let listing = present(held) ?? Listing(channel: held.channel, programme: programme(on: held.channel, at: cursorTime))
        if listing != held { highlighted = listing }
        // The remote that went to the days, or to the search, stays there.
        let onGrid = if case .listing = navigationFocus { true } else { false }
        if isActive, listing.selectionKey != held.selectionKey && onGrid || closed { claimFocus(.listing(listing)) }
    }

    private func handleChannelsChanged() {
        viewport.visibleIndices.removeAll()
        rowWindowStart = 0
        detail = nil
        returnToListing = nil
        guard let first = channels.items.first else {
            highlighted = nil
            return
        }
        let target = heldChannel ?? initial.flatMap { channels.item(id: $0.id) } ?? first
        scheduleVisibleProgrammesFetch(priority: target, immediate: true)
        preferCurrent(on: target, now: Date(), claimFocus: isActive)
    }

    private func channelRow(_ row: RowKey, now: Date) -> some View {
        let channel = row.channel, programmes = row.programmes
        let channelListing = Listing(channel: channel, programme: nil)
        let isFav = row.favorite
        let cellShape = RoundedRectangle(cornerRadius: Desk.tv(10), style: .continuous)

        return HStack(spacing: Desk.tv(10)) {
            Button { watch(channel) } label: {
                GuideCellFocus(key: channelListing.selectionKey, selection: selectionKey) { channelSelected in
                    HStack(spacing: Desk.tv(8)) {
                        GuideChannelLogo(name: channel.name, url: channel.logoURL, width: Desk.tv(48), height: Desk.tv(34))
                        Text(channel.name)
                            .font(Desk.font(.subheadline, .semibold))
                            .foregroundStyle(.white)
                            .lineLimit(2)
                            .minimumScaleFactor(0.8)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        if isFav {
                            Image(systemName: "star.fill")
                                .font(Desk.font(.caption2))
                                .foregroundStyle(.yellow)
                                .accessibilityHidden(true)
                        }
                    }
                    .padding(.horizontal, Desk.tv(10))
                    .frame(width: channelWidth, height: lineHeight, alignment: .leading)
                    .background(channelSelected ? themeAccent.opacity(0.22) : Color.black.opacity(0.28), in: cellShape)
                    .overlay {
                        cellShape.strokeBorder(FluxSelection.frame(channelSelected, otherwise: Color.white.opacity(0.09)),
                                               lineWidth: channelSelected ? FluxSelection.line : 0.8)
                            .allowsHitTesting(false)
                    }
                    .contentShape(cellShape)
                }
            }
            .buttonStyle(FluxBareButtonStyle())
            .focusEffectDisabled()
            .guideFocus($focus, equals: .listing(channelListing))
            .guideMove { moveInGrid(from: channelListing, key: $0) }
            .accessibilityLabel(channel.name)
            .accessibilityIdentifier("guide-channel-\(channel.id)")

            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    cellShape.fill(.white.opacity(0.035))
                        .overlay(cellShape.strokeBorder(.white.opacity(0.06), lineWidth: 0.5).allowsHitTesting(false))
                    if let missing = row.missing {
                        Text(InterfaceLanguage.text(missing))
                            .lineLimit(1)
                            .font(Desk.font(.caption))
                            .foregroundStyle(.secondary)
                            .padding(.leading, Desk.tv(13))
                    }
                    ForEach(Array(programmes.enumerated()), id: \.element.id) { index, programme in
                        let next = index + 1 < programmes.count ? programmes[index + 1].start : windowEnd
                        let start = max(windowStart, programme.start)
                        let end = min(windowEnd, programme.end, next)
                        if end > start {
                            let left = geo.size.width * start.timeIntervalSince(windowStart) / Self.span
                            let width = geo.size.width * end.timeIntervalSince(start) / Self.span
                            let listing = Listing(channel: channel, programme: programme)
                            let current = programme.start <= now && now < programme.end
                            let elapsedFraction: CGFloat = current
                                ? CGFloat(max(0, min(1, now.timeIntervalSince(start) / max(1, end.timeIntervalSince(start)))))
                                : 0
                            Button { openDetail(listing) } label: {
                                GuideCellFocus(key: listing.selectionKey, selection: selectionKey) { selected in
                                    HStack(spacing: 0) {
                                        if current {
                                            Rectangle()
                                                .fill(themeAccent.opacity(0.9))
                                                .frame(width: Desk.tv(3))
                                        }
                                        if width > Desk.tv(56) {
                                            VStack(alignment: .leading, spacing: Desk.tv(2)) {
                                                if width > Desk.tv(96) {
                                                    Text(time(programme.start))
                                                        .font(Desk.font(.caption2))
                                                        .monospacedDigit()
                                                        .foregroundStyle(current ? themeAccent : .secondary)
                                                }
                                                Text(programme.title)
                                                    .font(Desk.font(.subheadline, current || selected ? .semibold : .medium))
                                                    .foregroundStyle(.white)
                                                    .lineLimit(1)
                                            }
                                            .padding(.horizontal, min(Desk.tv(10), width * 0.18))
                                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                                        } else {
                                            Spacer(minLength: 0)
                                        }
                                    }
                                    .background {
                                        ZStack(alignment: .leading) {
                                            programmeBackground(current: current, selected: selected)
                                            if current && elapsedFraction > 0 {
                                                GeometryReader { cellGeo in
                                                    VStack(alignment: .leading, spacing: 0) {
                                                        themeAccent.opacity(selected ? 0.16 : 0.12)
                                                            .frame(width: cellGeo.size.width * elapsedFraction)
                                                        themeAccent.opacity(0.85)
                                                            .frame(width: cellGeo.size.width * elapsedFraction, height: Desk.tv(2.5))
                                                    }
                                                }
                                                .allowsHitTesting(false)
                                            }
                                        }
                                    }
                                    .clipShape(cellShape)
                                    .overlay {
                                        cellShape.strokeBorder(
                                            FluxSelection.frame(selected, otherwise: current ? themeAccent.opacity(0.38) : Color.white.opacity(0.10)),
                                            lineWidth: selected ? FluxSelection.line : 0.8
                                        )
                                        .allowsHitTesting(false)
                                    }
                                    .contentShape(cellShape)
                                }
                            }
                            .buttonStyle(FluxBareButtonStyle())
                            .focusEffectDisabled()
                            .guideFocus($focus, equals: .listing(listing))
                            .guideMove { moveInGrid(from: listing, key: $0) }
                            .accessibilityLabel("\(channel.name), \(time(programme.start)) – \(time(programme.end)), \(programme.title)")
                            .accessibilityIdentifier("guide-programme-\(channel.id)-\(programme.id)")
                            .frame(width: max(1, width - Desk.tv(3)), height: lineHeight)
                            .clipped()
                            .offset(x: left)
                        }
                    }
                }
            }
        }
        .frame(height: lineHeight)
    }

    private func programmeBackground(current: Bool, selected: Bool) -> Color {
        if selected { return current ? themeAccent.opacity(0.28) : Color.white.opacity(0.15) }
        if current { return themeAccent.opacity(0.16) }
        return Color.white.opacity(0.06)
    }

    private func syncSelectionKey() {
        #if os(macOS)
        let target: String?
        if isActive {
            if case let .listing(focused) = navigationFocus { target = focused.selectionKey }
            else if navigationFocus == nil { target = highlighted?.selectionKey }
            else { target = nil }
        } else {
            target = nil
        }
        if selectionKey.selectedKey != target {
            selectionKey.selectedKey = target
        }
        #endif
    }

    // MARK: - Preview & Detail

    /// Always as high as its three lines: with a summary or without one, the
    /// timetable above keeps its height and is not laid out again at each move.
    private func previewBar(now: Date) -> some View {
        ZStack(alignment: .topLeading) {
            VStack(alignment: .leading, spacing: Desk.tv(3)) {
                Text(verbatim: " ").font(Desk.font(.caption, .medium))
                Text(verbatim: " ").font(Desk.font(.headline, .bold))
                Text(verbatim: " ").font(Desk.font(.caption))
            }
            .lineLimit(1)
            .hidden()
            previewLines(now: now)
        }
        .frame(maxWidth: .infinity, minHeight: Desk.tv(64), alignment: .topLeading)
    }

    private func previewLines(now: Date) -> some View {
        VStack(alignment: .leading, spacing: Desk.tv(3)) {
            if let listing = highlighted {
                if let programme = listing.programme {
                    HStack(spacing: Desk.tv(8)) {
                        Text(listing.channel.name).foregroundStyle(themeAccent)
                        Text(verbatim: "·").foregroundStyle(.secondary)
                        Text("\(time(programme.start)) – \(time(programme.end))").monospacedDigit().foregroundStyle(.secondary)
                        if programme.start <= now && now < programme.end {
                            Text("En direct")
                                .font(Desk.font(.caption2, .semibold))
                                .foregroundStyle(themeAccent)
                        }
                        if let category = programme.category {
                            Text(verbatim: "·").foregroundStyle(.secondary)
                            Text(category).foregroundStyle(.secondary)
                        }
                    }
                    .font(Desk.font(.caption, .medium))
                    .lineLimit(1)
                    Text(programme.title)
                        .font(Desk.font(.headline, .bold))
                        .foregroundStyle(.white)
                        .lineLimit(1)
                    if let summary = programme.summary {
                        Text(summary)
                            .font(Desk.font(.caption))
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }
                } else {
                    Text(listing.channel.name)
                        .font(Desk.font(.headline, .semibold))
                        .foregroundStyle(.white)
                        .lineLimit(1)
                    Text(InterfaceLanguage.text(library.programmesMissing(for: listing.channel)))
                        .font(Desk.font(.caption))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            }
        }
    }

    private func detailView(_ listing: Listing) -> some View {
        let now = Date()
        let cardRadius = Desk.pt(20)
        return VStack(alignment: .leading, spacing: Desk.tv(14)) {
            HStack(spacing: Desk.tv(12)) {
                GuideChannelLogo(name: listing.channel.name, url: listing.channel.logoURL, width: Desk.tv(58), height: Desk.tv(40))
                VStack(alignment: .leading, spacing: Desk.tv(2)) {
                    Text(listing.channel.name)
                        .font(Desk.font(.headline, .semibold))
                        .foregroundStyle(themeAccent)
                        .lineLimit(1)
                    if !listing.channel.group.isEmpty {
                        Text(listing.channel.group)
                            .font(Desk.font(.caption))
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }
                }
                Spacer(minLength: 0)
            }
            if let programme = listing.programme {
                VStack(alignment: .leading, spacing: Desk.tv(6)) {
                    Text(programme.title)
                        .font(Desk.font(.title2, .bold))
                        .foregroundStyle(.white)
                        .lineLimit(2)
                        .accessibilityAddTraits(.isHeader)
                        .accessibilityIdentifier("guide-detail-title")
                    HStack(spacing: Desk.tv(8)) {
                        Text(detailDayLabel(programme.start))
                        Text(verbatim: "·")
                        Text("\(time(programme.start)) – \(time(programme.end))").monospacedDigit()
                        if programme.start <= now && now < programme.end {
                            Text("En direct")
                                .font(Desk.font(.caption, .semibold))
                                .foregroundStyle(themeAccent)
                        }
                        if let category = programme.category {
                            Text(verbatim: "·")
                            Text(category)
                        }
                    }
                    .font(Desk.font(.callout, .medium))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .minimumScaleFactor(0.85)
                    if let subtitle = programme.subtitle {
                        Text(subtitle)
                            .font(Desk.font(.headline))
                            .foregroundStyle(.white.opacity(0.9))
                            .lineLimit(2)
                    }
                }
                let summaryText = programme.summary ?? InterfaceLanguage.text("Aucune description disponible.")
                ViewThatFits(in: .vertical) {
                    Text(summaryText)
                        .font(Desk.font(.body))
                        .foregroundStyle(.white.opacity(0.88))
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .fixedSize(horizontal: false, vertical: true)
                    ScrollView {
                        Text(summaryText)
                            .font(Desk.font(.body))
                            .foregroundStyle(.white.opacity(0.88))
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .frame(maxHeight: Desk.tv(220))
                }
            } else {
                Text(InterfaceLanguage.text(library.programmesMissing(for: listing.channel)))
                    .font(Desk.font(.title3, .semibold))
                    .foregroundStyle(.secondary)
            }
            HStack(spacing: Desk.tv(12)) {
                Button { watch(listing.channel) } label: {
                    GuideActionPill(title: InterfaceLanguage.text("Regarder la chaîne"), symbol: "play.fill",
                                    prominent: true, focused: isActive && focus == .detailWatch, accent: themeAccent)
                }
                .buttonStyle(FluxBareButtonStyle())
                .focusEffectDisabled()
                .guideFocus($focus, equals: .detailWatch)
                .guideMove { moveInDetail(from: .detailWatch, key: $0) }
                .accessibilityIdentifier("guide-watch")

                if replayAvailable {
                    Button { watchReplay(listing) } label: {
                        GuideActionPill(title: InterfaceLanguage.text("Revoir"), symbol: "arrow.counterclockwise",
                                        prominent: true, focused: isActive && focus == .detailReplay, accent: themeAccent)
                    }
                    .buttonStyle(FluxBareButtonStyle())
                    .focusEffectDisabled()
                    .guideFocus($focus, equals: .detailReplay)
                    .guideMove { moveInDetail(from: .detailReplay, key: $0) }
                    .accessibilityIdentifier("guide-detail-replay")
                }
                Button(action: leaveDetail) {
                    GuideActionPill(title: InterfaceLanguage.text("Retour au guide"), symbol: "chevron.backward",
                                    prominent: false, focused: isActive && focus == .detailBack, accent: themeAccent)
                }
                .buttonStyle(FluxBareButtonStyle())
                .focusEffectDisabled()
                .guideFocus($focus, equals: .detailBack)
                .guideMove { moveInDetail(from: .detailBack, key: $0) }
                .accessibilityIdentifier("guide-detail-back")
            }
            .padding(.top, Desk.tv(2))
        }
        .padding(.horizontal, Desk.tv(24)).padding(.vertical, Desk.tv(20))
        .frame(maxWidth: Desk.tv(940), alignment: .leading)
        .clipShape(RoundedRectangle(cornerRadius: cardRadius, style: .continuous))
        .fluxWindow(radius: cardRadius)
        .shadow(color: .black.opacity(0.45), radius: Desk.pt(22), y: Desk.pt(10))
        .onAppear { claimFocus(.detailWatch) }
    }

    // MARK: - Navigation

    private func handleAction(_ action: RemoteAction) -> Bool {
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        fixtureKeyTrace?("handle \(action) from \(focusLabel(navigationFocus)), native \(focusLabel(focus))")
        #endif
        #if os(tvOS)
        if action == .playPause {
            if !searchingGuide { changeZone() }
            return true
        }
        #endif
        if searchingGuide { return false }
        if action == .back {
            if detail != nil { leaveDetail() } else { focus = nil; close() }
            return true
        }
        if let detail {
            switch action {
            case .left:
                moveInDetail(from: focus ?? .detailWatch, key: .leftArrow)
                return true
            case .right:
                moveInDetail(from: focus ?? .detailWatch, key: .rightArrow)
                return true
            case .select:
                if focus == .detailBack { leaveDetail() } else if focus == .detailReplay { watchReplay(detail) } else { watch(detail.channel) }
                return true
            #if os(macOS)
            case .playPause:
                watch(detail.channel)
                return true
            #endif
            default:
                return true
            }
        }
        // Closing the card and restoring its native responder are separate
        // events. The first command in the grid starts on the card's listing,
        // even if AppKit is still reporting a detail button or a toolbar item.
        let returning = returnToListing
        if returning != nil { returnToListing = nil }
        let selected = returning ?? activeListing
        #if os(macOS)
        if action == .playPause, let channel = selected?.channel {
            watch(channel)
            return true
        }
        #endif
        if returning == nil, let current = navigationFocus, isToolbarTarget(current) {
            switch action {
            case .left: moveInToolbar(from: current, key: .leftArrow); return true
            case .right: moveInToolbar(from: current, key: .rightArrow); return true
            case .down: moveInToolbar(from: current, key: .downArrow); return true
            case .select: activateToolbar(current); return true
            default: return true
            }
        }
        guard let listing = selected else {
            if let first = channels.items.first {
                preferCurrent(on: first, now: Date(), claimFocus: true)
            }
            return true
        }
        switch action {
        case .left: moveInGrid(from: listing, key: .leftArrow)
        case .right: moveInGrid(from: listing, key: .rightArrow)
        case .up: moveInGrid(from: listing, key: .upArrow)
        case .down: moveInGrid(from: listing, key: .downArrow)
        case .select:
            if listing.programme != nil { openDetail(listing) } else { watch(listing.channel) }
        default: break
        }
        return true
    }

    private func isToolbarTarget(_ target: Target) -> Bool {
        switch target {
        case .day, .now, .earlier, .later, .close, .retry, .search: return true
        default: return false
        }
    }

    private func activateToolbar(_ target: Target) {
        switch target {
        case .day(let offset): chooseDayOffset(offset)
        case .search: startProgrammeSearch()
        case .now: showNow()
        case .earlier: shiftWindow(by: -Self.span)
        case .later: shiftWindow(by: Self.span)
        case .close: close()
        case .retry: Task { await library.loadGuide(force: true) }
        default: break
        }
    }

    private func moveInToolbar(from target: Target, key: KeyEquivalent) {
        viewport.focusClaim &+= 1 // a move of the remote ends any claim of the focus
        viewport.remoteMoved = true
        let targets = toolbarTargets
        if key == .downArrow {
            #if os(tvOS)
            returnToGrid()
            #else
            if let listing = highlighted {
                moveKeyboardFocus(to: .listing(listing))
            } else if let first = channels.items.first {
                preferCurrent(on: first, now: Date(), claimFocus: true)
            }
            #endif
            return
        }
        guard let index = targets.firstIndex(of: target) else { return }
        if key == .leftArrow {
            if index > 0 {
                moveKeyboardFocus(to: targets[index - 1])
            } else if mode == .embedded, let exit = onExitToColumn {
                controller?.leave()
                focus = nil
                exit()
            }
        } else if key == .rightArrow, index + 1 < targets.count {
            moveKeyboardFocus(to: targets[index + 1])
        }
    }

    private func moveInDetail(from target: Target, key: KeyEquivalent) {
        viewport.focusClaim &+= 1 // a move of the remote ends any claim of the focus
        viewport.remoteMoved = true
        let actions: [Target] = replayAvailable ? [.detailWatch, .detailReplay, .detailBack] : [.detailWatch, .detailBack]
        guard let i = actions.firstIndex(of: target) else { return }
        if key == .leftArrow { focus = actions[max(0, i - 1)] }
        else if key == .rightArrow { focus = actions[min(actions.count - 1, i + 1)] }
    }

    private func moveInGrid(from listing: Listing, key: KeyEquivalent) {
        viewport.focusClaim &+= 1 // a move of the remote ends any claim of the focus
        viewport.remoteMoved = true
        var destination: Listing
        if key == .leftArrow || key == .rightArrow {
            if listing.programme == nil {
                viewport.followsProgrammes = false
                if key == .leftArrow {
                    if mode == .embedded, let exit = onExitToColumn {
                        controller?.leave()
                        focus = nil
                        exit()
                    }
                    return
                }
                if key == .rightArrow {
                    if let next = programme(on: listing.channel, at: cursorTime) {
                        let pick = Listing(channel: listing.channel, programme: next)
                        highlighted = pick
                        moveKeyboardFocus(to: .listing(pick))
                    } else if let later = laterProgramme(on: listing.channel) {
                        goTo(later, on: listing.channel)
                    }
                }
                return
            }
            let programmes = visibleProgrammes(listing.channel)
            let index = programmes.firstIndex { $0.id == listing.programme?.id } ?? -1
            let nextIndex = index + (key == .leftArrow ? -1 : 1)
            if programmes.indices.contains(nextIndex) {
                let next = programmes[nextIndex]
                cursorTime = max(windowStart, next.start)
                destination = Listing(channel: listing.channel, programme: next)
            } else if key == .leftArrow {
                #if os(macOS)
                if windowStart > anchorWindowStart || listing.channel.catchup != nil && windowStart > calendar.startOfDay(for: windowStart) {
                    shiftWindow(by: -Self.span, preferLast: true)
                    return
                }
                #endif
                // On TV, earlier time windows have a dedicated toolbar button.
                viewport.followsProgrammes = false
                destination = Listing(channel: listing.channel, programme: nil)
            } else {
                // Over the hours without any programme, straight to the next one.
                if let later = laterProgramme(on: listing.channel), later.start >= windowEnd.addingTimeInterval(Self.span) {
                    goTo(later, on: listing.channel)
                } else {
                    shiftWindow(by: Self.span, preferLast: false)
                }
                return
            }
        } else {
            guard let index = channels.index(of: listing.channel.id) else { return }
            let nextIndex = index + (key == .upArrow ? -1 : 1)
            guard channels.items.indices.contains(nextIndex) else {
                if nextIndex < 0 {
                    #if os(tvOS)
                    claimFocus(selectedDayTarget)
                    #else
                    moveKeyboardFocus(to: .day(dayOffsets.contains(selectedDayOffset) ? selectedDayOffset : (dayOffsets.first ?? 0)))
                    #endif
                }
                return
            }
            let channel = channels.items[nextIndex]
            ensureRowWindowCovers(nextIndex)
            if listing.programme != nil { viewport.followsProgrammes = true }
            destination = Listing(channel: channel, programme: viewport.followsProgrammes ? programme(on: channel, at: cursorTime) : nil)
        }
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        fixtureKeyTrace?("move \(focusLabel(.listing(listing))) → \(focusLabel(.listing(destination)))")
        #endif
        highlighted = destination
        moveKeyboardFocus(to: .listing(destination))
    }

    private func replayItem(_ listing: Listing) -> IPTVItem? {
        guard let listing = renewed(listing).flatMap(present), let programme = listing.programme else { return nil }
        return library.catchupItem(for: listing.channel, programme: programme)
    }

    private func watchReplay(_ listing: Listing) {
        guard let item = replayItem(listing) else {
            replayAvailable = false
            focus = .detailWatch
            return
        }
        watch(item)
    }

    private func openDetail(_ listing: Listing) {
        replayAvailable = replayItem(listing) != nil
        highlighted = listing
        detail = listing
        claimFocus(.detailWatch)
    }

    private func leaveDetail() {
        returnToListing = detail
        detail = nil
    }

    // MARK: - On-Demand Window Fetching

    private func programme(on channel: IPTVItem, at time: Date) -> EPGProgramme? {
        let shows = visibleProgrammes(channel)
        // Two that overlap: the one that began last, as the timetable draws them.
        return shows.last { $0.start <= time && time < $0.end } ?? shows.first { $0.start > time } ?? shows.last
    }

    /// The first programme of a channel after the hours on screen.
    private func laterProgramme(on channel: IPTVItem) -> EPGProgramme? {
        library.programmes(for: channel, from: windowEnd, limit: 1).first
    }

    private func goTo(_ programme: EPGProgramme, on channel: IPTVItem) {
        cursorTime = programme.start
        highlighted = Listing(channel: channel, programme: programme)
        windowEdgePreferLast = false
        windowStart = Self.halfHour(containing: programme.start, calendar: calendar)
    }

    private func preferCurrent(on channel: IPTVItem, now: Date, claimFocus shouldClaim: Bool) {
        cursorTime = now
        let listing = Listing(channel: channel, programme: startsOnChannel ? nil : programme(on: channel, at: now))
        highlighted = listing
        if shouldClaim { claimFocus(.listing(listing)) }
    }

    private func visibleProgrammes(_ item: IPTVItem) -> [EPGProgramme] {
        library.programmes(for: item, from: windowStart, before: windowEnd, limit: 256)
    }

    private func channelRowVisibilityChanged(_ index: Int, visible: Bool) {
        if visible { viewport.visibleIndices.insert(index) } else { viewport.visibleIndices.remove(index) }
        scheduleVisibleProgrammesFetch(priority: highlighted?.channel ?? initial, immediate: false)
    }

    private func scheduleVisibleProgrammesFetch(priority: IPTVItem? = nil, immediate: Bool) {
        viewport.fetchTask?.cancel()
        if immediate {
            requestVisibleProgrammes(priority: priority)
            return
        }
        viewport.fetchTask = Task { @MainActor in
            do { try await Task.sleep(nanoseconds: 70_000_000) } catch { return }
            guard !Task.isCancelled else { return }
            requestVisibleProgrammes(priority: priority)
        }
    }

    /// Requests only the rows currently on screen plus a small prefetch buffer
    /// (4 before, 6 after), capped at 32 channels — never all 24 665 channels.
    private func requestVisibleProgrammes(priority: IPTVItem? = nil) {
        let items = channels.items
        guard !items.isEmpty else { return }
        var wished: [IPTVItem] = []
        var seen: Set<String> = []
        func append(_ item: IPTVItem) {
            guard wished.count < 32, seen.insert(item.id).inserted else { return }
            wished.append(item)
        }
        if let priority, channels.item(id: priority.id) != nil { append(priority) }
        if !viewport.visibleIndices.isEmpty {
            let sorted = viewport.visibleIndices.sorted()
            for idx in sorted where items.indices.contains(idx) { append(items[idx]) }
            let low = max(0, (sorted.first ?? 0) - 4)
            let high = min(items.count - 1, (sorted.last ?? 0) + 6)
            if low <= high {
                for idx in low...high { append(items[idx]) }
            }
        } else {
            let start = priority.flatMap { channels.index(of: $0.id) } ?? 0
            let low = max(0, start - 2)
            let high = min(items.count - 1, start + 14)
            if low <= high {
                for idx in low...high { append(items[idx]) }
            }
        }
        library.wantProgrammes(for: wished)
    }
}

// MARK: - App-styled Guide Controls

private struct GuidePillLabel: View {
    let title: String
    let selected: Bool
    let focused: Bool
    let accent: Color

    var body: some View {
        let fill: Color = selected ? accent.opacity(0.30) : (focused ? Color.white.opacity(0.14) : Color.white.opacity(0.07))
        Text(verbatim: title)
            .font(Desk.font(.caption, selected || focused ? .semibold : .medium))
            .lineLimit(1)
            .fixedSize()
            .foregroundStyle(.white)
            .padding(.horizontal, Desk.tv(14))
            .padding(.vertical, Desk.tv(7))
            .background(fill, in: Capsule())
            .overlay {
                Capsule().strokeBorder(
                    FluxSelection.frame(focused, otherwise: selected ? accent.opacity(0.8) : Color.white.opacity(0.14)),
                    lineWidth: focused ? FluxSelection.line : 1
                )
                .allowsHitTesting(false)
            }
            .contentShape(Capsule())
    }
}

private struct GuideIconPill: View {
    let symbol: String
    let focused: Bool
    /// « Maintenant » while the guide shows the present hour.
    var selected = false
    var accent: Color = .cyan

    var body: some View {
        Image(systemName: symbol)
            .font(Desk.font(.caption, .semibold))
            .foregroundStyle(.white)
            .frame(width: Desk.tv(34), height: Desk.tv(34))
            .background(selected ? accent.opacity(0.30) : focused ? Color.white.opacity(0.16) : Color.white.opacity(0.08), in: Circle())
            .overlay {
                Circle().strokeBorder(FluxSelection.frame(focused, otherwise: selected ? accent.opacity(0.8) : Color.white.opacity(0.14)),
                                      lineWidth: focused ? FluxSelection.line : 1)
                    .allowsHitTesting(false)
            }
            .contentShape(Circle())
    }
}

private struct GuideActionPill: View {
    let title: String
    let symbol: String
    let prominent: Bool
    let focused: Bool
    let accent: Color

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Desk.tv(14), style: .continuous)
        let fill: Color = prominent ? accent.opacity(focused ? 0.42 : 0.30) : Color.white.opacity(focused ? 0.16 : 0.08)
        // Its sign only, as every key of the sheets (David, 19/12).
        Image(systemName: symbol)
            .font(Desk.font(.callout, .semibold))
            .frame(minWidth: Desk.tv(22))
            .foregroundStyle(.white)
            .padding(.horizontal, Desk.tv(14))
            .padding(.vertical, Desk.tv(11))
            .background(fill, in: shape)
            .overlay {
                shape.strokeBorder(
                    FluxSelection.frame(focused, otherwise: prominent ? accent.opacity(0.8) : Color.white.opacity(0.16)),
                    lineWidth: focused ? FluxSelection.line : 1
                )
                .allowsHitTesting(false)
            }
            .contentShape(shape)
            .signName(Text(verbatim: title), id: "guide-action-" + symbol, chosen: focused)
    }
}

private extension View {
    @ViewBuilder func guideMove(_ move: @escaping (KeyEquivalent) -> Void) -> some View {
        #if os(tvOS)
        onMoveCommand { direction in
            switch direction {
            case .left: move(.leftArrow)
            case .right: move(.rightArrow)
            case .up: move(.upArrow)
            case .down: move(.downArrow)
            @unknown default: break
            }
        }
        #else
        self
        #endif
    }

    @ViewBuilder func guideFocus<T: Hashable>(_ binding: FocusState<T?>.Binding, equals value: T) -> some View {
        #if os(macOS)
        focusable().focused(binding, equals: value).focusEffectDisabled()
        #else
        focused(binding, equals: value)
        #endif
    }
}
#endif

@MainActor extension IPTVLibrary {
    func catchupItem(for channel: IPTVItem, programme: EPGProgramme) -> IPTVItem? {
        guard programme.end <= Date(), mayOpen(channel),
              CatchupPlayback.isAvailable(channel: channel, programme: programme),
              let urls = try? playbackURLs(for: channel),
              let replay = urls.lazy.compactMap({ CatchupPlayback.item(channel: channel, programme: programme, liveURL: $0) }).first else { return nil }
        return authorizeReplay(replay, from: channel)
    }
}

