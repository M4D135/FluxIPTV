import SwiftUI
import QuartzCore
#if os(macOS)
import AppKit
#else
import UIKit
#endif

// MARK: - What is drawn over the picture during playback

extension View {
    /// A translucent highlight on the player's glass plate, with an edge visible over moving video.
    func playerGlassKey<S: InsettableShape>(_ shape: S, highlighted: Bool, restingOpacity: Double) -> some View {
        background(Color.white.opacity(highlighted ? 0.22 : restingOpacity), in: shape)
            .overlay(shape.strokeBorder(FluxSelection.frame(highlighted, otherwise: Color.white.opacity(0.18)), lineWidth: highlighted ? FluxSelection.line : 1)
                .allowsHitTesting(false))
    }
}

/// One action of the transport bar: its round key, which wears its sign only (David, 19/12). The name is
/// read aloud and is the tip of the Mac; a television writes it under the key it has chosen.
struct PlayerActionLabel: View {
    let symbol: String
    let title: String
    /// Play and pause stand out among the others.
    var prominent = false
    var highlighted = false
    /// A state that is on: a favourite, a muted sound, an open list.
    var active = false
    var tint: Color = .white
    /// A narrow window keeps the keys and leaves their names out.
    var compact = false
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.fluxRichMotion) private var richMotion

    static var width: CGFloat { Desk.pt(78) }

    var body: some View {
        let side = compact ? CGFloat(prominent ? 46 : 40) : Desk.pt(prominent ? 58 : 48)
        // Every key keeps the room of the largest one: their names line up.
        let room = compact ? CGFloat(46) : Desk.pt(58)
        VStack(spacing: Desk.pt(4)) {
            Image(systemName: symbol)
                .font(.system(size: compact ? (prominent ? 20 : 16) : Desk.pt(prominent ? 24 : 19), weight: .semibold))
                .foregroundStyle(active ? tint : Color.white)
                .frame(width: side, height: side)
                .playerGlassKey(Circle(), highlighted: highlighted, restingOpacity: prominent ? 0.16 : 0.10)
                // Over the picture, an invisible shadow would still be
                // drawn with every image of the video.
                .shadow(color: .black.opacity(highlighted ? 0.4 : 0), radius: highlighted ? 10 : 0, y: highlighted ? 5 : 0)
                .scaleEffect(highlighted && !reduceMotion ? 1.12 : 1)
                .frame(width: room, height: room)
            #if os(tvOS)
            if !compact {
                Text(LocalizedStringKey(title))
                    .font(Desk.font(.caption2, .semibold))
                    .foregroundStyle(.white)
                    .lineLimit(1).fixedSize()
                    .opacity(highlighted ? 1 : 0)
                    .accessibilityHidden(true)
            }
            #endif
        }
        .frame(width: compact ? side + 4 : Self.width)
        .opacity(isEnabled ? 1 : 0.34)
        .contentShape(Rectangle())
        .animation(reduceMotion || !richMotion ? nil : .spring(response: 0.24, dampingFraction: 0.78), value: highlighted)
    }
}

/// Position in a film or an episode, where a slider cannot be used.
struct PlayerProgressTrack: View {
    let fraction: Double

    var body: some View {
        GeometryReader { geometry in
            let height = geometry.size.height
            ZStack(alignment: .leading) {
                Capsule().fill(.white.opacity(0.24))
                Capsule().fill(.white)
                    .frame(width: max(height, geometry.size.width * CGFloat(min(1, max(0, fraction)))))
            }
        }
        .frame(height: Desk.pt(6))
    }
}

/// The time of a film or an episode on both sides of its position. It is the
/// one view that reads the progress, told 2.5 times a second while a film
/// plays: it is drawn again alone, and the desk around it stays as it is.
struct PlayerTimeline: View {
    let playback: PlaybackController
    @ObservedObject var progress: PlaybackProgress
    /// The slider of a Mac is held: the position the stream tells waits.
    @Binding var scrubbing: Bool
    let seek: (Double) -> Void
    let liveRange: () -> ClosedRange<Double>?
    let seekLive: (Double) -> Void
    let reveal: () -> Void
    #if !os(tvOS)
    @State private var scrubPosition: Double
    @State private var scrubRange: ClosedRange<Double>?
    #endif

    init(playback: PlaybackController, progress: PlaybackProgress, scrubbing: Binding<Bool>,
         seek: @escaping (Double) -> Void, liveRange: @escaping () -> ClosedRange<Double>?,
         seekLive: @escaping (Double) -> Void, reveal: @escaping () -> Void) {
        self.playback = playback
        self.progress = progress
        _scrubbing = scrubbing
        self.seek = seek
        self.liveRange = liveRange
        self.seekLive = seekLive
        self.reveal = reveal
        #if !os(tvOS)
        // The bar comes back in the middle of a film: its slider starts
        // where the film is, not at the beginning.
        _scrubPosition = State(initialValue: progress.position)
        #endif
    }

    var body: some View {
        HStack(spacing: Desk.pt(12)) {
            if let item = playback.playingItem, item.id.hasPrefix("replay:"), playback.replayChannel(item) != nil {
                Button { playback.returnToLive() } label: {
                    Label("Retour au direct", systemImage: "dot.radiowaves.left.and.right")
                }
                .deskKey()
                    .accessibilityIdentifier("player-replay-live")
            }
            Text(progress.liveWindowSeconds > 0 ? "−" + PlaybackController.timeLabel(progress.liveWindowSeconds) : progress.elapsed).font(Desk.font(.caption).monospacedDigit())
            #if os(tvOS)
            PlayerProgressTrack(fraction: progress.position)
                .accessibilityElement()
                .accessibilityLabel("Progression")
                .accessibilityValue(progress.liveWindowSeconds > 0 ? "−" + PlaybackController.timeLabel(progress.secondsBehindLive) : InterfaceLanguage.format("%@ sur %@", progress.elapsed, progress.duration))
            #else
            Slider(value: $scrubPosition, in: 0...1, onEditingChanged: { editing in
                if editing {
                    scrubRange = liveRange()
                } else if let range = scrubRange {
                    seekLive(range.lowerBound + scrubPosition * (range.upperBound - range.lowerBound))
                    scrubRange = nil
                } else {
                    seek(scrubPosition)
                }
                scrubbing = editing
                reveal()
            }).labelsHidden().tint(.white)
                .accessibilityLabel("Position de lecture")
                .onDisappear { scrubbing = false; scrubRange = nil; playback.dismissSeekPreview() }
                .onChange(of: scrubPosition) { _, value in
                    if scrubbing, scrubRange == nil { playback.previewSeek(value) }
                }
                .onChange(of: progress.position) { _, position in if !scrubbing { scrubPosition = position } }
            #endif
            Text(progress.liveWindowSeconds > 0
                 ? (progress.secondsBehindLive > 2 ? "−" + PlaybackController.timeLabel(progress.secondsBehindLive) + " · " : "") + InterfaceLanguage.text("Direct")
                 : progress.duration).font(Desk.font(.caption).monospacedDigit())
        }
        .overlay(alignment: .top) {
            if let preview = progress.seekPreview {
                VStack(spacing: 4) {
                    if let image = preview.image {
                        Image(decorative: image, scale: 1).resizable().scaledToFit().frame(maxWidth: 200, maxHeight: 112)
                    }
                    if preview.image == nil { Text("Aperçu indisponible").font(.caption) }
                    Text(verbatim: PlaybackController.timeLabel(preview.seconds)).monospacedDigit()
                }
                .padding(6).fluxThemedMedia(radius: Desk.pt(8))
                .alignmentGuide(.top) { $0.height + 4 }
                .allowsHitTesting(false)
                .accessibilityLabel("Position de lecture")
            }
        }
        .foregroundStyle(.white)
    }
}

/// Darkens the top and the foot of the picture, so that what is written
/// there stays readable over a bright image.
struct PlayerScrim: View {
    /// The banner of a channel stands at the foot only.
    var top = true

    var body: some View {
        GeometryReader { geometry in
            VStack(spacing: 0) {
                if top {
                    LinearGradient(colors: [.black.opacity(0.66), .black.opacity(0)], startPoint: .top, endPoint: .bottom)
                        .frame(height: geometry.size.height * 0.26)
                }
                Spacer(minLength: 0)
                LinearGradient(colors: [.black.opacity(0), .black.opacity(top ? 0.72 : 0.6)], startPoint: .top, endPoint: .bottom)
                    .frame(height: geometry.size.height * (top ? 0.42 : 0.3))
            }
        }
        .ignoresSafeArea().allowsHitTesting(false).accessibilityHidden(true)
    }
}

/// The banner of a channel at the foot of the picture, as a television
/// shows it when the channel changes: its number, its logo, its name on one
/// line, its category, what the stream is doing, the time, and what the
/// remote does from there. It stands alone over the picture: the commands
/// stay away while the channels are walked.
struct PlayerChannelBanner: View {
    enum Status: Equatable {
        case live, opening, failed
    }
    /// A key of the remote or of the keyboard, and what it does.
    struct Hint: Identifiable {
        var symbol: String? = nil
        var text: String? = nil
        let action: String
        var id: String { symbol ?? text ?? action }
    }

    let number: Int?
    let name: String
    let group: String
    let logoURL: URL?
    let favorite: Bool
    let status: Status
    let accent: Color
    var hints: [Hint] = []
    /// A narrow window keeps the channel and leaves the clock and the hints out.
    var compact = false
    #if os(macOS) || os(tvOS)
    var schedule: PlayerProgrammeSchedule?
    var guideStatus: EPGGuideStatus = .unavailable
    #endif

    var body: some View {
        HStack(alignment: .center, spacing: Desk.pt(compact ? 10 : 18)) {
            if let number {
                // A channel number is read at a glance, and never wraps.
                Text(String(number))
                    .font(.system(size: Desk.pt(compact ? 26 : 40), weight: .bold, design: .rounded).monospacedDigit())
                    .foregroundStyle(accent).lineLimit(1).fixedSize()
            }
            #if os(macOS) || os(tvOS)
            GuideChannelLogo(name: name, url: logoURL, width: Desk.pt(compact ? 46 : 74), height: Desk.pt(compact ? 32 : 48))
            #else
            ArtworkView(url: logoURL, fit: true) {
                Image(systemName: "tv").font(Desk.font(.title2)).foregroundStyle(.white.opacity(0.7))
            }
            .frame(width: Desk.pt(compact ? 46 : 74), height: Desk.pt(compact ? 32 : 48))
            .padding(Desk.pt(6))
            .background(.black.opacity(0.38), in: RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous))
            #endif
            VStack(alignment: .leading, spacing: Desk.tv(3)) {
                // The name is what the banner is for: it has the whole line,
                // up to the time, and shrinks before it is cut.
                HStack(alignment: .firstTextBaseline, spacing: Desk.pt(14)) {
                    Text(name).font(Desk.font(compact ? .headline : .title2, .bold))
                        .lineLimit(1).minimumScaleFactor(0.6)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if !compact {
                        clock.fixedSize()
                    }
                }
                HStack(spacing: Desk.pt(9)) {
                    statusBadge.fixedSize()
                    if !group.isEmpty {
                        Text(group).font(Desk.font(.callout)).foregroundStyle(.white.opacity(0.74)).lineLimit(1)
                    }
                    if favorite {
                        Image(systemName: "star.fill").font(Desk.font(.caption)).foregroundStyle(.yellow)
                    }
                    Spacer(minLength: Desk.pt(10))
                    if !compact && !hints.isEmpty {
                        HStack(spacing: Desk.pt(12)) { ForEach(hints) { hint($0) } }.fixedSize()
                    }
                }
                #if os(macOS) || os(tvOS)
                if let schedule {
                    ChannelBannerProgrammes(schedule: schedule, guideStatus: guideStatus,
                                            accent: accent, compact: compact)
                }
                #endif
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .foregroundStyle(.white)
        .padding(.horizontal, Desk.pt(compact ? 14 : 24)).padding(.vertical, Desk.tv(8))
        .frame(maxWidth: Desk.pt(900))
        #if os(macOS) || os(tvOS)
        .frame(height: Desk.tv(166))
        #endif
        .fluxThemedMedia(radius: Desk.pt(compact ? 20 : 30))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(number.map { InterfaceLanguage.format("Chaîne %lld, %@", $0, name) } ?? name)
        .accessibilityValue(spoken)
        .accessibilityIdentifier("player-banner")
    }

    @ViewBuilder private var clock: some View {
        #if os(macOS) || os(tvOS)
        if let schedule {
            clockLabel(schedule.now)
        } else {
            TimelineView(.everyMinute) { clockLabel($0.date) }
        }
        #else
        TimelineView(.everyMinute) { clockLabel($0.date) }
        #endif
    }

    private func clockLabel(_ date: Date) -> some View {
        Text(date.formatted(.dateTime.hour().minute())).font(Desk.font(.title3, .semibold).monospacedDigit())
    }

    private var spoken: String {
        let state: String
        switch status {
        case .live: state = InterfaceLanguage.text("En direct")
        case .opening: state = InterfaceLanguage.text("Ouverture")
        case .failed: state = InterfaceLanguage.text("Indisponible")
        }
        var parts = [state, group]
        #if os(macOS) || os(tvOS)
        if let schedule, let current = schedule.current {
            parts += [current.title, PlayerProgrammeSchedule.hours(current, relativeTo: schedule.now)]
            if let progress = schedule.progress { parts.append(progress.formatted(.percent.precision(.fractionLength(0)))) }
        }
        if let next = schedule?.next { parts.append(InterfaceLanguage.text("À suivre") + " " + next.title) }
        #endif
        return parts.filter { !$0.isEmpty }.joined(separator: ", ")
    }

    @ViewBuilder private var statusBadge: some View {
        switch status {
        case .live:
            HStack(spacing: Desk.pt(6)) {
                Circle().fill(.red).frame(width: Desk.pt(8), height: Desk.pt(8))
                Text("EN DIRECT").font(Desk.font(.caption, .bold)).tracking(0.8)
            }
        case .opening:
            HStack(spacing: Desk.pt(7)) {
                DeskSpinner().frame(width: Desk.pt(14), height: Desk.pt(14))
                Text("OUVERTURE…").font(Desk.font(.caption, .bold)).tracking(0.8)
            }
        case .failed:
            HStack(spacing: Desk.pt(6)) {
                Image(systemName: "exclamationmark.triangle.fill").font(Desk.font(.caption)).foregroundStyle(.yellow)
                Text("INDISPONIBLE").font(Desk.font(.caption, .bold)).tracking(0.8)
            }
        }
    }

    private func hint(_ hint: Hint) -> some View {
        HStack(spacing: Desk.pt(5)) {
            Group {
                if let symbol = hint.symbol { Image(systemName: symbol).font(Desk.system(9, .bold)) }
                else { Text(hint.text ?? "").font(Desk.system(9, .bold)) }
            }
            .padding(.horizontal, Desk.pt(6)).frame(minWidth: Desk.pt(22), minHeight: Desk.pt(20))
            .background(.white.opacity(0.16), in: RoundedRectangle(cornerRadius: Desk.pt(6), style: .continuous))
            Text(InterfaceLanguage.text(hint.action)).font(Desk.font(.caption2)).foregroundStyle(.white.opacity(0.72))
        }
    }
}

#if os(macOS) || os(tvOS)
/// Keep both lines in the layout while a channel’s guide arrives. Each stack
/// that draws a programme has a fixed set of children.
private struct ChannelBannerProgrammes: View {
    let schedule: PlayerProgrammeSchedule
    let guideStatus: EPGGuideStatus
    let accent: Color
    let compact: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: Desk.tv(3)) {
            Text(verbatim: " ").font(Desk.font(.headline, .bold)).hidden()
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay(alignment: .leading) { currentLine }
            Text(verbatim: " ").font(Desk.font(.caption)).hidden()
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay(alignment: .leading) {
                    followingLine.font(Desk.font(.caption)).foregroundStyle(.secondary)
                }
        }
        .frame(height: Desk.tv(56), alignment: .topLeading)
    }

    @ViewBuilder private var currentLine: some View {
        if let current = schedule.current {
            HStack(spacing: Desk.tv(9)) {
                Text(PlayerProgrammeSchedule.hours(current, relativeTo: schedule.now))
                    .font(Desk.font(.caption, .semibold).monospacedDigit()).foregroundStyle(accent)
                Text(current.title).font(Desk.font(.headline, .bold)).lineLimit(1)
            }
        } else {
            Text(PlayerProgrammeSchedule.emptyText(guideStatus)).font(Desk.font(.callout))
        }
    }

    @ViewBuilder private var followingLine: some View {
        switch (schedule.progress, schedule.next) {
        case let (fraction?, next?):
            HStack(spacing: Desk.tv(9)) {
                progress(fraction)
                followingProgramme(next)
            }
        case let (fraction?, nil):
            progress(fraction)
        case let (nil, next?):
            followingProgramme(next)
        case (nil, nil):
            EmptyView()
        }
    }

    private func progress(_ fraction: Double) -> some View {
        ProgressView(value: fraction)
            .progressViewStyle(.linear).tint(accent).frame(width: Desk.tv(compact ? 44 : 104))
    }

    private func followingProgramme(_ next: EPGProgramme) -> some View {
        HStack(spacing: Desk.tv(9)) {
            Text("À suivre").fontWeight(.semibold)
            Text(next.start, format: .dateTime.hour().minute()).monospacedDigit()
            Text(next.title).lineLimit(1)
        }
    }
}

/// The first position represents this instant, including a gap between listings.
struct PlayerProgrammeSchedule {
    let now: Date
    let current: EPGProgramme?
    let upcoming: [EPGProgramme]
    let selectedID: String?

    init(_ programmes: [EPGProgramme], current: EPGProgramme?, now: Date, selectedID: String? = nil) {
        self.now = now
        self.current = current
        upcoming = programmes.filter { $0.start > now }
        self.selectedID = selectedID
    }

    var index: Int? { upcoming.firstIndex { $0.id == selectedID } }
    var selected: EPGProgramme? { index.map { upcoming[$0] } ?? current }
    var progress: Double? {
        guard index == nil, let current else { return nil }
        return min(1, max(0, now.timeIntervalSince(current.start) / max(current.end.timeIntervalSince(current.start), 1)))
    }
    var next: EPGProgramme? { upcoming.dropFirst(index.map { $0 + 1 } ?? 0).first }
    var previousID: String? {
        guard let index, index > 0 else { return nil }
        return upcoming[index - 1].id
    }
    static func emptyText(_ status: EPGGuideStatus) -> String {
        switch status {
        case .loading: return InterfaceLanguage.text("Chargement des programmes…")
        case .failed: return InterfaceLanguage.text("Le guide est momentanément indisponible")
        default: return InterfaceLanguage.text("Programme en cours non communiqué")
        }
    }

    static func hours(_ programme: EPGProgramme, relativeTo now: Date) -> String {
        let clock = Date.FormatStyle.dateTime.hour().minute()
        func time(_ date: Date) -> String {
            Calendar.current.isDate(date, inSameDayAs: now) ? date.formatted(clock)
                : date.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated).hour().minute())
        }
        return time(programme.start) + " – " + time(programme.end)
    }
}

/// The same title, running time and progress appear on the zapping banner and
/// on the programme selected with the remote. Progress follows the EPG clock.
private struct PlayerProgrammeSummary: View {
    let schedule: PlayerProgrammeSchedule
    let status: EPGGuideStatus
    let accent: Color
    var compact = false

    var body: some View {
        VStack(alignment: .leading, spacing: Desk.pt(5)) {
            if let programme = schedule.selected {
                HStack(alignment: .firstTextBaseline, spacing: Desk.pt(12)) {
                    Text(schedule.index == nil ? "En ce moment" : "À venir")
                        .foregroundStyle(accent).font(Desk.font(.caption, .bold))
                    Text(PlayerProgrammeSchedule.hours(programme, relativeTo: schedule.now))
                        .font(Desk.font(.caption, .semibold).monospacedDigit()).foregroundStyle(.secondary)
                }
                Text(programme.title).font(Desk.font(compact ? .headline : .title2, .bold))
                    .lineLimit(2).fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("programme-title")
                if let progress = schedule.progress {
                    ProgressView(value: progress)
                        .progressViewStyle(.linear).tint(accent)
                        .accessibilityLabel("Progression du programme")
                }
            } else {
                Text(PlayerProgrammeSchedule.emptyText(status))
            }
            if let next = schedule.next {
                HStack(spacing: Desk.pt(8)) {
                    Text("À suivre").fontWeight(.semibold)
                    Text(next.start, format: .dateTime.hour().minute()).monospacedDigit()
                    Text(next.title).lineLimit(1)
                }
                .font(Desk.font(.callout)).foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Consults the watched channel's listings without owning or controlling its player.
struct PlayerProgrammeBrowser: View {
    let channel: String
    let logoURL: URL?
    let schedule: PlayerProgrammeSchedule
    let status: EPGGuideStatus
    let details: EPGProgramme?
    let summaryPage: Int
    let availableWidth: CGFloat
    let compact: Bool
    let accent: Color
    let focus: FocusState<String?>.Binding
    let focusedID: String?
    let activate: (String) -> Void
    let move: (RemoteAction) -> Void

    static let card = "programme-card", guide = "programme-guide", live = "programme-live"

    static func pages(for programme: EPGProgramme, compact: Bool, availableWidth: CGFloat) -> [String] {
        let outerPadding = Desk.tv(compact ? 10 : 16)
        let width = min(availableWidth, Desk.pt(850)) - 2 * (outerPadding + Desk.pt(30 + 8 + 14))
        let summary = programme.summary?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        #if os(macOS)
        let titleFont = NSFont.systemFont(ofSize: Desk.tv(30), weight: .bold)
        #else
        let titleFont = UIFont.systemFont(ofSize: Desk.tv(30), weight: .bold)
        #endif
        let extras = [programme.subtitle, programme.category].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: "  ·  ")
        // Long metadata is available in full in the reading area below its single-line heading.
        let overflow = [programme.title, extras].filter {
            !$0.isEmpty && ($0 as NSString).size(withAttributes: [.font: titleFont]).width > width
        }
        let text = (overflow + [summary.isEmpty ? InterfaceLanguage.text("Résumé non communiqué") : summary]).joined(separator: " — ")
        return MediaDetailReading.pages(text, width: width, height: Desk.tv(86), navigationHeight: 0,
                                        fontSize: Desk.tv(23), lineSpacing: 0)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Desk.tv(8)) {
            HStack(spacing: Desk.pt(8)) {
                GuideChannelLogo(name: channel, url: logoURL, width: Desk.pt(compact ? 38 : 54), height: Desk.pt(compact ? 26 : 34))
                Text(channel).lineLimit(1)
                Spacer(minLength: 0)
                Text(schedule.now, format: .dateTime.hour().minute()).monospacedDigit()
            }
            .font(Desk.font(.callout, .semibold)).foregroundStyle(.secondary)
            HStack(spacing: Desk.pt(8)) {
                arrow(.left)
                action(Self.card) {
                    VStack(alignment: .leading, spacing: Desk.tv(3)) {
                        if let details {
                            Text(PlayerProgrammeSchedule.hours(details, relativeTo: schedule.now)).font(Desk.font(.caption, .semibold))
                            Text(details.title).font(Desk.font(.title2, .bold)).lineLimit(1)
                            let extras = [details.subtitle, details.category].compactMap { $0 }.filter { !$0.isEmpty }
                            if !extras.isEmpty { Text(extras.joined(separator: "  ·  ")).font(Desk.font(.callout, .semibold)).lineLimit(1) }
                            let pages = Self.pages(for: details, compact: compact, availableWidth: availableWidth)
                            Text(pages[min(summaryPage, pages.count - 1)])
                                .font(Desk.font(.body)).frame(height: Desk.tv(86), alignment: .topLeading)
                            Text(pages.count > 1 ? "\(summaryPage + 1) / \(pages.count)" : " ")
                                .font(Desk.font(.caption)).monospacedDigit()
                        } else {
                            PlayerProgrammeSummary(schedule: schedule, status: status, accent: accent, compact: compact)
                            if schedule.selected != nil {
                                Label("Détails du programme", systemImage: "info.circle").font(Desk.font(.caption))
                            }
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .frame(height: Desk.tv(204), alignment: .topLeading)
                }
                arrow(.right)
            }
            HStack(spacing: Desk.pt(12)) {
                action(Self.guide) { Label(InterfaceLanguage.text("Guide TV"), systemImage: "calendar") }
                action(Self.live) { Label("Retour au direct", systemImage: "tv") }
                Spacer(minLength: 0)
            }
            .font(Desk.font(.callout, .semibold))
        }
        .padding(Desk.tv(compact ? 10 : 16)).frame(maxWidth: Desk.pt(850))
        .frame(height: Desk.tv(350))
        .foregroundStyle(.white)
        .fluxThemedMedia(radius: Desk.pt(24))
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("programme-panel")
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        .background(CatalogDetailControlFrameProbe(identifier: "programme-panel").allowsHitTesting(false))
        #endif
    }

    private func arrow(_ direction: RemoteAction) -> some View {
        let left = direction == .left
        let available: Bool
        if let details {
            let count = Self.pages(for: details, compact: compact, availableWidth: availableWidth).count
            available = left ? summaryPage > 0 : summaryPage + 1 < count
        } else {
            available = left ? schedule.index != nil : schedule.next != nil
        }
        let icon = Image(systemName: left ? "chevron.left" : "chevron.right")
            .font(Desk.font(.headline)).frame(width: Desk.pt(30), height: Desk.pt(44))
        #if os(macOS)
        return Button { move(direction) } label: { icon }.buttonStyle(.plain)
            .focusable(false).disabled(!available)
            .accessibilityLabel(left ? "Précédent" : "Suivant")
        #else
        return icon.opacity(available ? 1 : 0.18).accessibilityHidden(true)
        #endif
    }

    private func action<Content: View>(_ id: String, @ViewBuilder label: @escaping () -> Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: Desk.pt(12))
        return Button { activate(id) } label: {
            FluxFocused(id: id, logical: focusedID == id) { lit in
                label().padding(.horizontal, Desk.pt(14)).padding(.vertical, Desk.pt(9))
                    .playerGlassKey(shape, highlighted: lit, restingOpacity: 0.09)
                    .contentShape(shape)
            }
        }
        .buttonStyle(FluxBareButtonStyle())
        .playerFocus(focus, id: id).id(id)
        .accessibilityIdentifier(id)
        .accessibilityLabel(accessibleLabel(id))
        .accessibilityValue(id == Self.card ? accessibleProgramme : "")
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        .background(CatalogDetailControlFrameProbe(identifier: id, spokenText: accessibleLabel(id) + "\n" + accessibleProgramme)
            .allowsHitTesting(false))
        #endif
        #if os(tvOS)
        .onMoveCommand { direction in
            if FluxRemoteKeys.shared.receiveMove(direction) { return }
            switch direction {
            case .left: move(.left)
            case .right: move(.right)
            case .up: move(.up)
            case .down: move(.down)
            @unknown default: break
            }
        }
        #if FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: id).allowsHitTesting(false))
        #endif
        #endif
    }

    private func accessibleLabel(_ id: String) -> String {
        switch id {
        case Self.guide: return InterfaceLanguage.text("Guide TV")
        case Self.live: return InterfaceLanguage.text("Retour au direct")
        default:
            if let programme = details ?? schedule.selected { return programme.title }
            return PlayerProgrammeSchedule.emptyText(status)
        }
    }

    private var accessibleProgramme: String {
        var parts = [channel]
        if let programme = details ?? schedule.selected {
            parts.append(PlayerProgrammeSchedule.hours(programme, relativeTo: schedule.now))
        }
        if details == nil, let progress = schedule.progress {
            parts.append(progress.formatted(.percent.precision(.fractionLength(0))))
        }
        if let details {
            parts += [details.subtitle, details.category].compactMap { $0 }
            let pages = Self.pages(for: details, compact: compact, availableWidth: availableWidth)
            parts.append(pages[min(summaryPage, pages.count - 1)])
        } else if let next = schedule.next {
            parts.append(InterfaceLanguage.text("À suivre") + " " + next.title)
        }
        return parts.joined(separator: ", ")
    }
}
#endif

/// A small turning arc: the wheel of the system is too large on a television
/// to stand in a line of text. Core Animation turns it by itself: drawn
/// again by the app thirty times a second, it took the time of the channel
/// that was opening, on the television that had least of it.
struct DeskSpinner: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        DeskSpinnerArc(turns: !reduceMotion, lineWidth: Desk.pt(2.2))
            .accessibilityHidden(true)
    }
}

#if os(macOS)
private struct DeskSpinnerArc: NSViewRepresentable {
    let turns: Bool
    let lineWidth: CGFloat
    func makeNSView(context: Context) -> DeskSpinnerView { DeskSpinnerView() }
    func updateNSView(_ view: DeskSpinnerView, context: Context) { view.configure(turns: turns, lineWidth: lineWidth) }
}
#else
private struct DeskSpinnerArc: UIViewRepresentable {
    let turns: Bool
    let lineWidth: CGFloat
    func makeUIView(context: Context) -> DeskSpinnerView { DeskSpinnerView() }
    func updateUIView(_ view: DeskSpinnerView, context: Context) { view.configure(turns: turns, lineWidth: lineWidth) }
}
#endif

#if os(macOS)
private typealias DeskPlatformView = NSView
#else
private typealias DeskPlatformView = UIView
#endif

/// The arc of `DeskSpinner`, turned by the render server.
private final class DeskSpinnerView: DeskPlatformView {
    private let arc = CAShapeLayer()
    private var turns = true
    private var lineWidth: CGFloat = 2
    private static let turnKey = "turn"

    override init(frame: CGRect) {
        super.init(frame: frame)
        #if os(macOS)
        wantsLayer = true
        layer?.addSublayer(arc)
        #else
        isUserInteractionEnabled = false
        backgroundColor = .clear
        layer.addSublayer(arc)
        #endif
        arc.fillColor = nil
        arc.strokeColor = CGColor(gray: 1, alpha: 1)
        arc.lineCap = .round
        arc.strokeStart = 0.08
        arc.strokeEnd = 0.78
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    func configure(turns: Bool, lineWidth: CGFloat) {
        let reshape = lineWidth != self.lineWidth
        self.turns = turns
        self.lineWidth = lineWidth
        if reshape { place() }
        spin()
    }

    #if os(macOS)
    override func layout() { super.layout(); place() }
    override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); spin() }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    #else
    override func layoutSubviews() { super.layoutSubviews(); place() }
    override func didMoveToWindow() { super.didMoveToWindow(); spin() }
    #endif

    private func place() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        let side = min(bounds.width, bounds.height)
        arc.bounds = CGRect(x: 0, y: 0, width: side, height: side)
        arc.position = CGPoint(x: bounds.midX, y: bounds.midY)
        arc.lineWidth = lineWidth
        let inset = lineWidth / 2
        arc.path = side > lineWidth ? CGPath(ellipseIn: arc.bounds.insetBy(dx: inset, dy: inset), transform: nil) : nil
        CATransaction.commit()
    }

    /// Turns while it is in a window, and stands still when motion is reduced.
    private func spin() {
        guard turns, window != nil else { arc.removeAnimation(forKey: Self.turnKey); return }
        guard arc.animation(forKey: Self.turnKey) == nil else { return }
        let turn = CABasicAnimation(keyPath: "transform.rotation.z")
        turn.fromValue = 0
        // Clockwise, as it turned: the layers of a Mac have their y upwards.
        #if os(macOS)
        turn.toValue = -2 * Double.pi
        #else
        turn.toValue = 2 * Double.pi
        #endif
        turn.duration = 0.9
        turn.repeatCount = .infinity
        turn.isRemovedOnCompletion = false
        arc.add(turn, forKey: Self.turnKey)
    }
}

/// Identifiers of the audio and subtitle rows, shared by their panel and by
/// the navigation of a keyboard.
enum PlayerTracks {
    static let buttonID = "tracks"
    static let closeID = "tracks-close"
    static func audioID(_ id: String) -> String { "track-audio-" + id }
    static func subtitleID(_ id: String?) -> String { "track-sub-" + (id ?? "off") }

    /// Rows a keyboard walks: the close button, then both columns side by side.
    static func rows(audio: [PlaybackTrack], subtitles: [PlaybackTrack], canBeOff: Bool) -> [[String]] {
        let left = audio.map { audioID($0.id) }
        let right = (canBeOff && !subtitles.isEmpty ? [subtitleID(nil)] : []) + subtitles.map { subtitleID($0.id) }
        var rows: [[String]] = [[closeID]]
        for index in 0..<max(left.count, right.count) {
            rows.append((index < left.count ? [left[index]] : []) + (index < right.count ? [right[index]] : []))
        }
        return rows
    }

    /// Row that receives the remote when the panel opens: the audio in use.
    static func entry(audio: [PlaybackTrack], subtitles: [PlaybackTrack], canBeOff: Bool) -> String {
        if let current = audio.first(where: \.selected) ?? audio.first { return audioID(current.id) }
        return rows(audio: audio, subtitles: subtitles, canBeOff: canBeOff).dropFirst().first?.first ?? closeID
    }
}

/// Languages of the media on screen: the audio on the left, the subtitles on
/// the right. Choosing a row applies it at once; nothing is to be saved.
struct PlayerTracksPanel: View {
    let audio: [PlaybackTrack]
    let subtitles: [PlaybackTrack]
    let subtitlesCanBeOff: Bool
    /// On a phone held upright, the subtitles stand under the sound.
    var stacked = false
    /// Row under the remote or the keyboard.
    let focusedID: String?
    let systemFocus: FocusState<String?>.Binding
    let accent: Color
    let selectAudio: (String) -> Void
    let selectSubtitle: (String?) -> Void
    let close: () -> Void
    @State private var hovered: String?

    private static var rowHeight: CGFloat { Desk.pt(42) }
    private static var rowGap: CGFloat { Desk.pt(5) }
    /// Row drawn as selected with the keyboard of a Mac. On a television
    /// each row reads the focus of the system from itself: tvOS 26 does not
    /// draw the panel again for a focus binding read here.
    private var shownID: String? { focusedID }

    var body: some View {
        VStack(alignment: .leading, spacing: Desk.pt(12)) {
            HStack(spacing: Desk.pt(10)) {
                Label("Audio et sous-titres", systemImage: "captions.bubble.fill")
                    .font(Desk.font(.headline)).foregroundStyle(.white)
                Spacer(minLength: Desk.pt(8))
                closeButton
            }
            let columns = stacked ? AnyLayout(VStackLayout(alignment: .leading, spacing: Desk.pt(14)))
                : AnyLayout(HStackLayout(alignment: .top, spacing: Desk.pt(14)))
            columns {
                column("AUDIO", count: audio.count, note: audio.isEmpty ? "Ce flux n’annonce pas ses pistes audio." : nil) {
                    ForEach(audio) { track in
                        row(PlayerTracks.audioID(track.id), title: track.title, selected: track.selected) { selectAudio(track.id) }
                    }
                }
                column("SOUS-TITRES", count: subtitles.isEmpty ? 0 : subtitles.count + (subtitlesCanBeOff ? 1 : 0),
                       note: subtitles.isEmpty ? "Ce flux n’annonce aucun sous-titre." : nil) {
                    if subtitlesCanBeOff && !subtitles.isEmpty {
                        row(PlayerTracks.subtitleID(nil), title: InterfaceLanguage.text("Désactivés"), selected: !subtitles.contains(where: \.selected)) { selectSubtitle(nil) }
                    }
                    ForEach(subtitles) { track in
                        row(PlayerTracks.subtitleID(track.id), title: track.title, selected: track.selected) { selectSubtitle(track.id) }
                    }
                }
            }
        }
        .padding(Desk.pt(18))
        .frame(maxWidth: Desk.pt(700))
        .fluxThemedMedia(radius: Desk.pt(28))
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Audio et sous-titres")
    }

    private var closeButton: some View {
        let id = PlayerTracks.closeID
        return Button(action: close) {
            FluxFocused(logical: shownID == id) { focused in
                let lit = focused || hovered == id
                Image(systemName: "xmark").font(Desk.system(13, .bold))
                    .foregroundStyle(.white)
                    .frame(width: Desk.pt(34), height: Desk.pt(34))
                    .playerGlassKey(Circle(), highlighted: lit, restingOpacity: 0.12)
                    .contentShape(Circle())
            }
        }
        .buttonStyle(FluxBareButtonStyle())
        .playerFocus(systemFocus, id: id).id(id)
        .accessibilityLabel("Fermer").accessibilityIdentifier(id)
        #if !os(tvOS)
        .onHover { hovered = $0 ? id : (hovered == id ? nil : hovered) }
        #endif
    }

    /// Five rows show at once; a longer list scrolls under the remote.
    private func column<Rows: View>(_ title: String, count: Int, note: String?, @ViewBuilder rows: () -> Rows) -> some View {
        let shown = CGFloat(min(max(count, 1), 5))
        return VStack(alignment: .leading, spacing: Desk.pt(8)) {
            Text(LocalizedStringKey(title)).font(Desk.system(11, .bold)).tracking(1.6).foregroundStyle(.white.opacity(0.55))
            if let note {
                Text(LocalizedStringKey(note)).font(Desk.font(.callout)).foregroundStyle(.white.opacity(0.7))
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, minHeight: Self.rowHeight, alignment: .leading)
            } else {
                ScrollView {
                    VStack(spacing: Self.rowGap) { rows() }
                        // Room for the focus ring of the first and last row.
                        .padding(.vertical, 2)
                }
                .frame(height: shown * Self.rowHeight + (shown - 1) * Self.rowGap + 4)
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        #if os(tvOS)
        .focusSection()
        #endif
    }

    private func row(_ id: String, title: String, selected: Bool, action: @escaping () -> Void) -> some View {
        let shape = RoundedRectangle(cornerRadius: Desk.pt(12), style: .continuous)
        return Button(action: action) {
            FluxFocused(logical: shownID == id) { focused in
                let lit = focused || hovered == id
                HStack(spacing: Desk.pt(10)) {
                    Image(systemName: selected ? "checkmark.circle.fill" : "circle")
                        .font(Desk.font(.body))
                        .foregroundStyle(selected ? accent : Color.white.opacity(0.7))
                    Text(title).font(Desk.font(.callout, selected ? .semibold : .regular)).lineLimit(1)
                        .foregroundStyle(.white)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, Desk.pt(12)).frame(height: Self.rowHeight)
                .playerGlassKey(shape, highlighted: lit, restingOpacity: selected ? 0.14 : 0.06)
                .contentShape(shape)
            }
        }
        .buttonStyle(FluxBareButtonStyle())
        .playerFocus(systemFocus, id: id).id(id)
        .accessibilityIdentifier(id)
        .accessibilityLabel(title).accessibilityValue(selected ? "Sélectionnée" : "")
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: id).allowsHitTesting(false))
        #endif
        #if !os(tvOS)
        .onHover { hovered = $0 ? id : (hovered == id ? nil : hovered) }
        #endif
    }
}

#if os(tvOS)
/// The key of signs the remote is on, and where it stands.
struct SignNamePlace {
    let id: String
    let title: Text
    let bounds: Anchor<CGRect>
}

struct SignNameKey: PreferenceKey {
    static var defaultValue: [SignNamePlace] { [] }
    static func reduce(value: inout [SignNamePlace], nextValue: () -> [SignNamePlace]) {
        value.append(contentsOf: nextValue())
    }
}

/// The name of the chosen key, under it for a moment and above everything of the screen, as the bubble of
/// the other ports (`showKeyNames`, 19/12); over the key when the bottom of the screen has no room for it.
private struct SignNameBubble: View {
    let title: Text
    let box: CGRect
    let screen: CGSize
    @State private var shown = true

    var body: some View {
        let gap = Desk.pt(12), margin = Desk.pt(16)
        let below = box.maxY + gap + Desk.pt(64) <= screen.height
        Color.clear
            .frame(width: box.width, height: box.height)
            .overlay(alignment: below ? .bottom : .top) {
                title
                    .font(Desk.font(.caption, .semibold)).foregroundStyle(.white)
                    .lineLimit(1).fixedSize()
                    .padding(.horizontal, Desk.pt(14)).padding(.vertical, Desk.pt(7))
                    .background(Color(white: 0.07).opacity(0.95), in: RoundedRectangle(cornerRadius: Desk.pt(10), style: .continuous))
                    .shadow(color: .black.opacity(0.6), radius: Desk.pt(10), y: Desk.pt(3))
                    .alignmentGuide(HorizontalAlignment.center) { d in
                        box.midX - min(max(box.midX - d.width / 2, margin), screen.width - margin - d.width)
                    }
                    .alignmentGuide(below ? VerticalAlignment.bottom : VerticalAlignment.top) { d in
                        below ? d[.top] - gap : d[.bottom] + gap
                    }
                    .opacity(shown ? 1 : 0)
            }
            .offset(x: box.minX, y: box.minY)
            .task {
                try? await Task.sleep(for: .seconds(2.1))
                withAnimation(.easeOut(duration: 0.4)) { shown = false }
            }
    }
}

/// `signName` for a key that does not keep its own choice: the key tells whether the remote is on it.
private struct ChosenSignName: ViewModifier {
    let title: Text
    let id: String
    @Environment(\.isFocused) private var isFocused

    func body(content: Content) -> some View { content.signName(title, id: id, chosen: isFocused) }
}
#endif

extension View {
    /// A key that wears its sign only (David, 19/12 : « n'ecris rien dans les boutons … juste des logos et
    /// symbole faciles a comprendre ») : its name is read aloud, is the tip of the Mac, and is written under
    /// the key a television has chosen, by the `signNames()` of its screen.
    @ViewBuilder func signName(_ title: Text, id: String, chosen: Bool) -> some View {
        #if os(tvOS)
        self.accessibilityLabel(title)
            .anchorPreference(key: SignNameKey.self, value: .bounds) { chosen ? [SignNamePlace(id: id, title: title, bounds: $0)] : [] }
        #else
        self.accessibilityLabel(title).help(title)
        #endif
    }

    /// The same, inside the label of a key, which knows whether the remote is on it.
    @ViewBuilder func signName(_ title: Text, id: String) -> some View {
        #if os(tvOS)
        modifier(ChosenSignName(title: title, id: id))
        #else
        self.accessibilityLabel(title).help(title)
        #endif
    }

    /// Where a screen writes the name of its chosen key of signs, above all it shows (tvOS). Each sheet
    /// and each cover is a screen of its own.
    @ViewBuilder func signNames() -> some View {
        #if os(tvOS)
        self.overlayPreferenceValue(SignNameKey.self) { places in
            GeometryReader { proxy in
                if let place = places.last {
                    SignNameBubble(title: place.title, box: proxy[place.bounds], screen: proxy.size).id(place.id)
                }
            }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
        .transformPreference(SignNameKey.self) { $0 = [] }
        #else
        self
        #endif
    }
}

/// The label of a plain key of signs: `Button(action: close) { FluxSign("xmark", "Fermer") }`.
struct FluxSign: View {
    let symbol: String
    let title: String

    init(_ symbol: String, _ title: String) {
        self.symbol = symbol
        self.title = title
    }

    var body: some View {
        Image(systemName: symbol).signName(Text(LocalizedStringKey(title)), id: "sign-" + title)
    }
}

/// A key of the desk that shows by itself when the remote is on it: white
/// with a dark ink, as everywhere on a television. A pointer lights it too.
struct DeskKeyStyle: ButtonStyle {
    var prominent = false
    var tint: Color = .cyan
    /// A row whose text is what it shows — a programme found — keeps its whole frame around it.
    var framed = false

    func makeBody(configuration: Configuration) -> some View {
        Key(configuration: configuration, prominent: prominent, tint: tint, framed: framed)
    }

    private struct Key: View {
        let configuration: ButtonStyleConfiguration
        let prominent: Bool
        let tint: Color
        let framed: Bool
        @Environment(\.isFocused) private var isFocused
        @Environment(\.isEnabled) private var isEnabled
        @Environment(\.accessibilityReduceMotion) private var reduceMotion
        @Environment(\.fluxRichMotion) private var richMotion
        /// The keyboard of the settings of a Mac is on this key.
        @Environment(\.deskTargeted) private var targeted
        @State private var hovered = false

        var body: some View {
            let lit = (isFocused || hovered || targeted) && isEnabled
            Group {
                if framed {
                    let shape = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
                    configuration.label
                        .font(Desk.font(.body, .semibold))
                        .multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                        .foregroundStyle(FluxSelection.ink(lit, otherwise: Color.white))
                        .padding(.horizontal, Desk.pt(18)).padding(.vertical, Desk.pt(10))
                        .background(FluxSelection.fill(lit, otherwise: Color.white.opacity(0.10)), in: shape)
                        .overlay(shape.strokeBorder(FluxSelection.frame(lit, otherwise: Color.white.opacity(0.18)), lineWidth: lit ? FluxSelection.line : 1).allowsHitTesting(false))
                        .scaleEffect(configuration.isPressed ? 0.97 : lit && !reduceMotion ? 1.04 : 1)
                        .contentShape(shape)
                } else {
                    configuration.label
                        .labelStyle(DeskKeyLabelStyle(lit: lit, pressed: configuration.isPressed,
                                                      prominent: prominent, tint: tint, reduceMotion: reduceMotion))
                }
            }
                .opacity(isEnabled ? 1 : 0.4)
                .animation(reduceMotion || !richMotion ? nil : .easeOut(duration: 0.14), value: lit)
                #if os(tvOS)
                // It leans with the thumb, as every control under the remote (0.9.18).
                .fluxFocusLift(lit, in: RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous), grow: 1, angle: 3)
                #else
                .onHover { hovered = $0 }
                #endif
        }
    }

    /// The symbol alone is the key; the name is written beside it, outside the
    /// key, and runs to a second line rather than being cut (David, 19/12).
    private struct DeskKeyLabelStyle: LabelStyle {
        let lit: Bool
        let pressed: Bool
        let prominent: Bool
        let tint: Color
        let reduceMotion: Bool

        func makeBody(configuration: Configuration) -> some View {
            let shape = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
            HStack(spacing: Desk.pt(12)) {
                configuration.icon
                    .font(Desk.font(.body, .semibold))
                    .frame(minWidth: Desk.pt(22))
                    .foregroundStyle(FluxSelection.ink(lit, otherwise: Color.white))
                    .padding(.horizontal, Desk.pt(14)).padding(.vertical, Desk.pt(10))
                    .background(FluxSelection.fill(lit, otherwise: prominent ? tint.opacity(0.34) : Color.white.opacity(0.10)), in: shape)
                    .overlay(shape.strokeBorder(FluxSelection.frame(lit, otherwise: Color.white.opacity(0.18)), lineWidth: lit ? FluxSelection.line : 1).allowsHitTesting(false))
                    .scaleEffect(pressed ? 0.97 : lit && !reduceMotion ? 1.04 : 1)
                configuration.title
                    .font(Desk.font(.body))
                    .foregroundStyle(Color.white.opacity(lit ? 1 : 0.86))
                    .multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .contentShape(Rectangle())
        }
    }
}

private extension View {
    /// Keep native parallax on television labels. Mac controls draw their
    /// own highlight instead of the system focus ring.
    @ViewBuilder func playerFocus(_ binding: FocusState<String?>.Binding, id: String) -> some View {
        #if os(tvOS)
        self.focused(binding, equals: id).fluxPointerTarget(id, binding)
        #else
        self.focusable().focused(binding, equals: id).focusEffectDisabled()
        #endif
    }
}
