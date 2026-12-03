#if os(macOS) || os(tvOS)
import SwiftUI

struct ProgrammeGuideRequest: Identifiable {
    let id = UUID()
    let channels: CatalogSlice
    let initial: IPTVItem?
    var startsOnChannel = false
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
        ArtworkView(url: url, fit: true) {
            if initials.isEmpty {
                Image(systemName: "tv")
            } else {
                Text(verbatim: initials)
                    .font(.system(size: min(height * 0.45, width * 0.31), weight: .bold, design: .rounded))
                    .minimumScaleFactor(0.65).lineLimit(1)
            }
        }
        .foregroundStyle(.white)
        .padding(min(height, width) * 0.09)
        .frame(width: width, height: height)
        .background(Color(red: 0.30, green: 0.34, blue: 0.39),
                    in: RoundedRectangle(cornerRadius: height * 0.16, style: .continuous))
        .accessibilityHidden(true)
    }
}

/// The channel column stays in place while the two-hour window advances.
struct ProgrammeGuideView: View {
    @EnvironmentObject private var library: IPTVLibrary
    @Environment(\.calendar) private var calendar
    @Environment(\.locale) private var locale
    let request: ProgrammeGuideRequest
    let watch: (IPTVItem) -> Void
    let close: () -> Void

    private struct Listing: Hashable {
        let channel: IPTVItem
        let programme: EPGProgramme?
    }

    private enum Target: Hashable {
        case listing(Listing), close, now, earlier, later, day, back, watch, retry
    }

    @State private var windowStart = Self.halfHour(containing: Date(), calendar: .current)
    @State private var highlighted: Listing?
    @State private var detail: Listing?
    @State private var returnToListing: Listing?
    @FocusState private var focus: Target?
    @State private var cursorTime = Date()

    private static let span: TimeInterval = 2 * 60 * 60
    private var windowEnd: Date { windowStart.addingTimeInterval(Self.span) }
    private var lineHeight: CGFloat { Desk.tv(74) }
    private var channelWidth: CGFloat { Desk.tv(248) }
    private var accent: Color { Color(red: 0.39, green: 0.89, blue: 0.89) }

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
        return date.formatted(Date.FormatStyle(locale: locale, calendar: calendar).weekday(.wide).day().month(.wide))
    }

    var body: some View {
        ZStack(alignment: .topLeading) {
            VStack(alignment: .leading, spacing: Desk.tv(16)) {
                toolbar
                if request.channels.items.isEmpty {
                    Text("Aucune chaîne dans cette sélection.").font(.headline)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    if library.guideStatus != .ready {
                        sourceStatus
                    }
                    TimelineView(.everyMinute) { clock in
                        VStack(alignment: .leading, spacing: Desk.tv(14)) {
                            timetable(now: clock.date)
                            if let highlighted { preview(highlighted, now: clock.date) }
                        }
                    }
                }
            }
            .opacity(detail == nil ? 1 : 0)
            .disabled(detail != nil)
            .allowsHitTesting(detail == nil)
            .accessibilityHidden(detail != nil)
            if let detail { detailView(detail) }
        }
        .padding(Desk.tv(36))
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Color(red: 0.055, green: 0.064, blue: 0.079))
        .preferredColorScheme(.dark)
        #if os(macOS)
        .frame(minWidth: 620, idealWidth: 1040, minHeight: 420, idealHeight: 660)
        #endif
        .accessibilityElement(children: .contain).accessibilityIdentifier("live-programme-guide")
        .onExitCommand { if detail != nil { leaveDetail() } else { close() } }
        .onAppear { if request.channels.items.isEmpty { focus = .close } }
        .onChange(of: focus) { _, target in
            if detail == nil, returnToListing == nil, case let .listing(value) = target { highlighted = value }
        }
        #if os(macOS)
        .onKeyPress(keys: [.leftArrow, .rightArrow, .upArrow, .downArrow, .return, .space], phases: [.down, .repeat]) { key in
            guard detail == nil, let listing = activeListing else { return .ignored }
            if key.key == .return || key.key == .space {
                if key.phase == .down { openDetail(listing) }
            } else {
                moveInGrid(from: listing, key: key.key)
            }
            return .handled
        }
        #endif
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        .background(CatalogDetailControlFrameProbe(identifier: "guide-view-" + (detail?.programme?.title ?? highlighted?.programme?.title ?? ""),
                                                 selected: detail != nil).allowsHitTesting(false))
        #endif
        .task(id: returnToListing) {
            guard let listing = returnToListing else { return }
            await Task.yield()
            guard !Task.isCancelled, detail == nil else { return }
            highlighted = listing
            focus = .listing(listing)
            returnToListing = nil
        }
        .task(id: library.selectedSourceID) { await library.monitorGuide() }
    }

    private var activeListing: Listing? {
        if case let .listing(listing) = focus { return listing }
        return focus == nil ? highlighted : nil
    }

    private var toolbar: some View {
        HStack(spacing: Desk.tv(13)) {
            icon("xmark", label: "Fermer", id: "guide-close", target: .close, action: close)
            Text("Guide TV").font(.system(size: Desk.tv(41), weight: .bold)).accessibilityAddTraits(.isHeader)
            Spacer(minLength: Desk.tv(4))
            Menu {
                ForEach(-1..<7, id: \.self) { offset in
                    if let day = calendar.date(byAdding: .day, value: offset, to: Date()) {
                        Button(dayLabel(day)) { chooseDay(day) }
                    }
                }
            } label: {
                Label(dayLabel(windowStart), systemImage: "calendar").lineLimit(1)
            }
            .font(Desk.font(.callout, .semibold)).fixedSize().guideFocus($focus, equals: .day)
            .accessibilityIdentifier("guide-day")
            Button("Maintenant", action: showNow)
                .buttonStyle(GuideButtonStyle()).guideFocus($focus, equals: .now).accessibilityIdentifier("guide-now")
            icon("chevron.left", label: "Plus tôt", id: "guide-earlier", target: .earlier) {
                windowStart = windowStart.addingTimeInterval(-Self.span)
            }
            icon("chevron.right", label: "Plus tard", id: "guide-later", target: .later) {
                windowStart = windowEnd
            }
        }
    }

    private func showNow() {
        let now = Date()
        cursorTime = now
        windowStart = Self.halfHour(containing: now, calendar: calendar)
        guard let channel = highlighted?.channel ?? request.initial ?? request.channels.items.first else { return }
        let current = library.currentProgramme(for: channel, at: now)
        let listing = Listing(channel: channel, programme: current)
        highlighted = listing
        focus = .listing(listing)
    }

    private func chooseDay(_ date: Date) {
        windowStart = calendar.date(bySettingHour: calendar.component(.hour, from: windowStart),
                                    minute: calendar.component(.minute, from: windowStart),
                                    second: 0, of: date) ?? calendar.startOfDay(for: date)
    }

    private func icon(_ symbol: String, label: LocalizedStringKey, id: String, target: Target,
                      action: @escaping () -> Void) -> some View {
        Button(action: action) { Image(systemName: symbol).frame(minWidth: Desk.tv(22)) }
            .buttonStyle(GuideButtonStyle()).guideFocus($focus, equals: target)
            #if os(macOS)
            .keyboardShortcut(target == .close || target == .back ? .cancelAction : nil)
            #endif
            .accessibilityLabel(label).accessibilityIdentifier(id)
    }

    @ViewBuilder private var sourceStatus: some View {
        HStack(spacing: Desk.tv(12)) {
            if library.guideStatus == .loading {
                ProgressView().controlSize(.small)
                Text("Chargement du guide…")
            } else {
                Image(systemName: "calendar")
                Text(library.guideStatus == .failed ? "Le guide est momentanément indisponible."
                     : library.guideStatus == .disabled ? "Le guide des programmes est désactivé dans les réglages."
                     : "Aucun guide fourni pour cette source.")
                if library.guideStatus == .failed {
                    Button("Réessayer") { Task { await library.loadGuide(force: true) } }
                        .buttonStyle(GuideButtonStyle()).guideFocus($focus, equals: .retry)
                }
            }
        }.font(Desk.font(.callout)).foregroundStyle(.secondary)
    }

    private func timetable(now: Date) -> some View {
        VStack(alignment: .leading, spacing: Desk.tv(7)) {
            HStack(spacing: Desk.tv(12)) {
                Text("Chaînes").font(Desk.font(.callout, .semibold)).frame(width: channelWidth, alignment: .leading)
                HStack(spacing: 0) {
                    ForEach(0..<4) { tick in
                        Text(time(windowStart.addingTimeInterval(Double(tick) * 1800)))
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }.monospacedDigit().font(Desk.font(.caption, .semibold))
            }.foregroundStyle(.secondary)
            ScrollViewReader { reader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: Desk.tv(5)) {
                        ForEach(request.channels.items) { channel in
                            channelRow(channel, now: now).id(channel.id)
                        }
                    }
                }
                .onAppear {
                    guard let channel = highlighted?.channel ?? request.initial ?? request.channels.items.first else { return }
                    reader.scrollTo(channel.id, anchor: .center)
                    if let highlighted { focus = .listing(highlighted) }
                    else { preferCurrent(on: channel, now: now) }
                }
                .onChange(of: library.guideStatus) { _, status in
                    if status == .ready, !request.startsOnChannel, highlighted?.programme == nil,
                       let channel = highlighted?.channel ?? request.initial { preferCurrent(on: channel, now: Date()) }
                }
                .onChange(of: highlighted?.channel.id) { _, id in
                    if let id { reader.scrollTo(id) }
                }
                .onChange(of: windowStart) { _, _ in
                    guard let channel = highlighted?.channel ?? request.initial else { return }
                    cursorTime = max(windowStart, min(cursorTime, windowEnd.addingTimeInterval(-1)))
                    let staysOnChannel = highlighted?.programme == nil
                    highlighted = Listing(channel: channel, programme: staysOnChannel ? nil : programme(on: channel, at: cursorTime))
                    if case .listing = focus { focus = highlighted.map(Target.listing) }
                    reader.scrollTo(channel.id)
                }
            }
        }
    }

    private func moveInGrid(from listing: Listing, key: KeyEquivalent) {
        var destination: Listing
        if key == .leftArrow || key == .rightArrow {
            if listing.programme == nil {
                if key == .rightArrow, let next = programme(on: listing.channel, at: cursorTime) {
                    let pick = Listing(channel: listing.channel, programme: next)
                    highlighted = pick
                    focus = .listing(pick)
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
            } else if nextIndex == -1, listing.programme != nil {
                destination = Listing(channel: listing.channel, programme: nil)
            } else {
                windowStart = windowStart.addingTimeInterval(key == .leftArrow ? -Self.span : Self.span)
                return
            }
        } else {
            guard let index = request.channels.index(of: listing.channel.id) else { return }
            let nextIndex = index + (key == .upArrow ? -1 : 1)
            guard request.channels.items.indices.contains(nextIndex) else {
                if nextIndex < 0 { focus = .now }
                return
            }
            let channel = request.channels.items[nextIndex]
            destination = Listing(channel: channel, programme: listing.programme == nil ? nil : programme(on: channel, at: cursorTime))
        }
        highlighted = destination
        focus = .listing(destination)
    }

    private func programme(on channel: IPTVItem, at time: Date) -> EPGProgramme? {
        let shows = visibleProgrammes(channel)
        return shows.first { $0.start <= time && time < $0.end } ?? shows.first { $0.start > time } ?? shows.last
    }

    private func preferCurrent(on channel: IPTVItem, now: Date) {
        cursorTime = now
        let listing = Listing(channel: channel, programme: request.startsOnChannel ? nil : programme(on: channel, at: now))
        highlighted = listing
        focus = .listing(listing)
    }

    private func visibleProgrammes(_ item: IPTVItem) -> [EPGProgramme] {
        library.programmes(for: item, from: windowStart, before: windowEnd, limit: 256)
    }

    private func channelRow(_ channel: IPTVItem, now: Date) -> some View {
        let programmes = visibleProgrammes(channel)
        let channelListing = Listing(channel: channel, programme: nil)
        return HStack(spacing: Desk.tv(12)) {
            Button { openDetail(channelListing) } label: {
                HStack(spacing: Desk.tv(9)) {
                    GuideChannelLogo(name: channel.name, url: channel.logoURL, width: Desk.tv(62), height: Desk.tv(42))
                    Text(channel.name).lineLimit(2)
                }.frame(maxWidth: .infinity, alignment: .leading)
            }
            .buttonStyle(GuideButtonStyle(selected: highlighted == channelListing && (focus == nil || focus == .listing(channelListing)))).frame(width: channelWidth)
            .guideFocus($focus, equals: .listing(channelListing))
            .guideMove { moveInGrid(from: channelListing, key: $0) }
            .accessibilityIdentifier("guide-channel-\(channel.id)")
            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    RoundedRectangle(cornerRadius: Desk.tv(10)).fill(.white.opacity(0.035))
                    if programmes.isEmpty {
                        Text("Programme non communiqué").lineLimit(1).font(Desk.font(.caption))
                            .foregroundStyle(.secondary).padding(.leading, Desk.tv(13))
                    }
                    ForEach(Array(programmes.enumerated()), id: \.element.id) { index, programme in
                        let next = index + 1 < programmes.count ? programmes[index + 1].start : windowEnd
                        let start = max(windowStart, programme.start)
                        let end = min(windowEnd, programme.end, next)
                        if end > start {
                            let left = geo.size.width * start.timeIntervalSince(windowStart) / Self.span
                            let width = geo.size.width * end.timeIntervalSince(start) / Self.span
                            let listing = Listing(channel: channel, programme: programme)
                            Button { openDetail(listing) } label: {
                                VStack(alignment: .leading, spacing: Desk.tv(3)) {
                                    if width > Desk.tv(100) {
                                        Text(time(programme.start)).font(Desk.font(.caption2)).monospacedDigit()
                                    }
                                    Text(programme.title).lineLimit(1)
                                }
                                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                            }
                            .buttonStyle(GuideButtonStyle(current: programme.start <= now && now < programme.end, tile: true,
                                                          selected: highlighted == listing && (focus == nil || focus == .listing(listing))))
                            .guideFocus($focus, equals: .listing(listing))
                            .guideMove { moveInGrid(from: listing, key: $0) }
                            .accessibilityLabel("\(channel.name), \(time(programme.start)) – \(time(programme.end)), \(programme.title)")
                            .accessibilityIdentifier("guide-programme-\(channel.id)-\(programme.id)")
                            .frame(width: max(1, width - Desk.tv(3)), height: lineHeight).clipped()
                            .offset(x: left)
                        }
                    }
                    if windowStart <= now && now < windowEnd {
                        Rectangle().fill(accent.opacity(0.82)).frame(width: Desk.tv(2))
                            .offset(x: geo.size.width * now.timeIntervalSince(windowStart) / Self.span)
                            .allowsHitTesting(false).accessibilityHidden(true)
                    }
                }
            }
        }.frame(height: lineHeight)
    }

    private func openDetail(_ listing: Listing) {
        highlighted = listing
        detail = listing
        focus = .back
    }

    private func leaveDetail() {
        returnToListing = detail
        detail = nil
    }

    private func preview(_ listing: Listing, now: Date) -> some View {
        VStack(alignment: .leading, spacing: Desk.tv(5)) {
            if let programme = listing.programme {
                HStack {
                    Text(listing.channel.name)
                    Text(verbatim: "·")
                    Text("\(time(programme.start)) – \(time(programme.end))").monospacedDigit()
                    if programme.start <= now && now < programme.end { Text("En direct").foregroundStyle(accent) }
                }.font(Desk.font(.caption, .medium)).foregroundStyle(.secondary)
                Text(programme.title).font(Desk.font(.title3, .bold)).lineLimit(1)
                if let summary = programme.summary { Text(summary).font(Desk.font(.callout)).lineLimit(2).foregroundStyle(.secondary) }
            } else {
                Text(listing.channel.name).font(Desk.font(.title3, .semibold)).lineLimit(1)
            }
        }.frame(maxWidth: .infinity, minHeight: Desk.tv(95), alignment: .topLeading)
    }

    private func detailView(_ listing: Listing) -> some View {
        VStack(alignment: .leading, spacing: Desk.tv(23)) {
            icon("chevron.left", label: "Retour au guide", id: "guide-detail-back", target: .back, action: leaveDetail)
            Text(listing.channel.name).font(Desk.font(.headline)).foregroundStyle(accent)
            if let programme = listing.programme {
                Text(programme.title).font(.system(size: Desk.tv(48), weight: .bold))
                    .accessibilityAddTraits(.isHeader).accessibilityIdentifier("guide-detail-title")
                HStack {
                    Text(dayLabel(programme.start))
                    Text("\(time(programme.start)) – \(time(programme.end))").monospacedDigit()
                    if let category = programme.category { Text(category) }
                }.font(Desk.font(.headline)).foregroundStyle(.secondary)
                if let subtitle = programme.subtitle { Text(subtitle).font(Desk.font(.headline)) }
                ScrollView {
                    Text(programme.summary ?? InterfaceLanguage.text("Aucune description disponible."))
                        .font(Desk.font(.body)).frame(maxWidth: .infinity, alignment: .leading)
                }
            } else {
                Text("Programme non communiqué").font(Desk.font(.title2))
                Spacer()
            }
            Button { watch(listing.channel) } label: { Label("Regarder la chaîne", systemImage: "play.fill") }
                .buttonStyle(GuideButtonStyle(current: true)).guideFocus($focus, equals: .watch)
                .accessibilityIdentifier("guide-watch")
        }.onAppear { focus = .back }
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

private struct GuideButtonStyle: ButtonStyle {
    var current = false
    var tile = false
    var selected = false
    @Environment(\.isFocused) private var focused

    func makeBody(configuration: Configuration) -> some View {
        let light = focused || selected || configuration.isPressed
        configuration.label
            .font(Desk.font(.callout, .semibold))
            .foregroundStyle(FluxSelection.ink(light, otherwise: Color.white))
            .padding(.horizontal, Desk.tv(tile ? 11 : 14)).padding(.vertical, Desk.tv(tile ? 4 : 9))
            .frame(minHeight: Desk.tv(tile ? 30 : 46))
            .background(FluxSelection.fill(light, otherwise: current ? Color(red: 0.11, green: 0.32, blue: 0.34) : Color.white.opacity(0.095)),
                        in: RoundedRectangle(cornerRadius: Desk.tv(10), style: .continuous))
            .contentShape(Rectangle())
    }
}
#endif
