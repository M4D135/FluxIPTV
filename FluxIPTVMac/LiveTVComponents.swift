import SwiftUI
import Combine
import AVFoundation
#if os(macOS)
import AppKit
#else
import UIKit
#endif

#if os(macOS)
/// Track the fixed cell in its scroll view while SwiftUI draws the enlarged tile above it.
struct CatalogCellPointerArea: NSViewRepresentable {
    let hover: (Bool) -> Void

    func makeNSView(context: Context) -> CatalogCellPointerView {
        let view = CatalogCellPointerView()
        view.clipsToBounds = true
        return view
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: CatalogCellPointerView, context: Context) -> CGSize? {
        guard let width = proposal.width, let height = proposal.height else { return nil }
        return CGSize(width: width, height: height)
    }

    func updateNSView(_ view: CatalogCellPointerView, context: Context) {
        view.hover = hover
    }
}

final class CatalogCellPointerView: NSView {
    var hover: ((Bool) -> Void)?
    private var area: NSTrackingArea?

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        guard area == nil else { return }
        let tracking = NSTrackingArea(rect: .zero, options: [.inVisibleRect, .activeInKeyWindow, .mouseEnteredAndExited, .mouseMoved],
                                      owner: self, userInfo: nil)
        addTrackingArea(tracking)
        area = tracking
    }

    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func mouseEntered(with event: NSEvent) { hover?(true) }
    override func mouseMoved(with event: NSEvent) { hover?(true) }
    override func mouseExited(with event: NSEvent) { hover?(false) }
}
#endif

/// Large television tiles and compact desktop rows share the same channel
/// data. The surrounding button owns focus; only its selected tile gets video.
/// The days a channel can be watched again, when its provider says them
/// ("⟲ 7 j" on the page): a mark beside its number, never a control.
struct LiveTVCatchupMark: View {
    let days: UInt8
    let size: CGFloat

    var body: some View {
        HStack(spacing: size * 0.22) {
            Image(systemName: "clock.arrow.circlepath").font(.system(size: size * 0.9, weight: .medium))
            Text("\(String(days)) j").font(.system(size: size, weight: .medium).monospacedDigit())
        }
        .fixedSize()
    }
}

extension IPTVItem {
    /// The number shown for a channel: the one its provider gives it, or
    /// its place in the list on screen, as on the page.
    func shownNumber(place: Int) -> Int { channelNumber.map { Int($0) } ?? place }
}

struct LiveTVChannelLabel: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let item: IPTVItem
    let number: Int
    let favorite: Bool
    let highlighted: Bool
    let accent: Color
    var preview: LiveTVPreviewController? = nil
    var delay: LiveTVPreviewDelay = .three
    var automaticPreview = true

    private var logoSize: CGFloat {
        #if os(tvOS)
        72
        #else
        52
        #endif
    }

    var body: some View {
        #if os(tvOS)
        televisionTile
        #else
        HStack(spacing: 14) {
            ArtworkView(url: item.logoURL ?? ChannelLogoCache.address(for: item), fit: true, size: .logo) {
                Image(systemName: "tv").font(.title2).foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .padding(7)
            .frame(width: logoSize, height: logoSize)
            .background(.white.opacity(0.09), in: RoundedRectangle(cornerRadius: 12))
            .clipped()
            VStack(alignment: .leading, spacing: 6) {
                Text(item.name)
                    .font(.headline).lineLimit(2)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Text(item.group).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                HStack(spacing: 5) {
                    Circle().fill(.red.opacity(0.9)).frame(width: 5, height: 5)
                    Text("DIRECT").font(.system(size: 9, weight: .semibold)).tracking(1)
                    Text(verbatim: "· \(item.shownNumber(place: number))").font(.caption2.monospacedDigit()).foregroundStyle(.secondary)
                    if let days = item.catchupDays { LiveTVCatchupMark(days: days, size: 10).foregroundStyle(.secondary) }
                }
            }
            if favorite {
                Image(systemName: "star.fill").font(.caption).foregroundStyle(.yellow)
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, minHeight: logoSize + 32, alignment: .leading)
        .background(highlighted ? accent.opacity(0.20) : .black.opacity(0.25), in: RoundedRectangle(cornerRadius: 19))
        .overlay {
            RoundedRectangle(cornerRadius: 19)
                .strokeBorder(FluxSelection.frame(highlighted, otherwise: Color.white.opacity(0.11)), lineWidth: highlighted ? FluxSelection.line : 0.8)
                .allowsHitTesting(false)
        }
        .contentShape(RoundedRectangle(cornerRadius: 19))
        .scaleEffect(highlighted && !reduceMotion ? 1.018 : 1)
        .offset(y: highlighted && !reduceMotion ? -2 : 0)
        .shadow(color: .black.opacity(highlighted ? 0.32 : 0), radius: highlighted ? 12 : 0, x: 0, y: highlighted ? 9 : 0)
        #endif
    }

    #if os(tvOS)
    private var televisionTile: some View {
        VStack(alignment: .leading, spacing: 12) {
            ZStack(alignment: .topTrailing) {
                if let preview {
                    // ContentView passes its single preview controller only to
                    // the focused tile. Other channels retain static artwork.
                    LiveTVPreviewScreen(preview: preview, item: item, delay: delay, automatic: automaticPreview)
                } else {
                    channelArtwork
                }
                HStack(spacing: 9) {
                    Text(String(format: "%02d", item.shownNumber(place: number))).font(.system(size: 18, weight: .semibold, design: .monospaced))
                    if favorite { Image(systemName: "star.fill").font(.system(size: 18)).foregroundStyle(.yellow) }
                    if let days = item.catchupDays { LiveTVCatchupMark(days: days, size: 16) }
                }
                .foregroundStyle(.white.opacity(0.88))
                .padding(.horizontal, 10).padding(.vertical, 6)
                .background(.black.opacity(0.70), in: Capsule())
                .padding(13)
            }
            Text(item.name)
                .font(.system(size: 27, weight: .semibold)).lineLimit(2, reservesSpace: true)
                .foregroundStyle(.white)
                .frame(maxWidth: .infinity, alignment: .leading)
            Text(item.group)
                .font(.system(size: 20, weight: .medium)).lineLimit(1)
                .foregroundStyle(.white.opacity(0.57))
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(highlighted ? Color(red: 0.10, green: 0.13, blue: 0.17) : Color(red: 0.035, green: 0.045, blue: 0.065),
                    in: RoundedRectangle(cornerRadius: 24))
        .overlay {
            RoundedRectangle(cornerRadius: 24)
                .strokeBorder(FluxSelection.frame(highlighted, otherwise: Color.white.opacity(0.08)), lineWidth: highlighted ? FluxSelection.strong : 1)
                .allowsHitTesting(false)
        }
        .contentShape(RoundedRectangle(cornerRadius: 24))
        .scaleEffect(highlighted && !reduceMotion ? 1.025 : 1)
        .offset(y: highlighted && !reduceMotion ? -3 : 0)
    }

    private var channelArtwork: some View {
        GeometryReader { geometry in
            ZStack(alignment: .bottomLeading) {
                Color(red: 0.065, green: 0.080, blue: 0.11)
                if let backdrop = item.backdropURL {
                    ArtworkView(url: backdrop, fit: false) { Color.clear }
                        .frame(width: geometry.size.width, height: geometry.size.height).clipped()
                } else {
                    ArtworkView(url: item.logoURL ?? ChannelLogoCache.address(for: item), fit: true) {
                        Image(systemName: "tv.fill").font(.system(size: 64, weight: .light)).foregroundStyle(.white.opacity(0.5))
                    }
                    .frame(width: geometry.size.width * 0.66, height: geometry.size.height * 0.64)
                    .frame(width: geometry.size.width, height: geometry.size.height)
                }
                Label("EN DIRECT", systemImage: "circle.fill")
                    .font(.system(size: 15, weight: .bold)).tracking(0.5)
                    .foregroundStyle(.white)
                    .padding(.horizontal, 10).padding(.vertical, 7)
                    .background(.black.opacity(0.72), in: Capsule())
                    .padding(13)
            }
        }
        .aspectRatio(16.0 / 9.0, contentMode: .fit)
        .clipShape(RoundedRectangle(cornerRadius: 20))
    }
    #endif
}

/// One channel of the desk list: logo, name, category and position. The row
/// under the pointer, or selected by the remote, grows; the selected channel
/// feeds the preview panel.
struct LiveTVChannelRow: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let item: IPTVItem
    let number: Int
    let favorite: Bool
    let highlighted: Bool
    let accent: Color
    /// A tile of the table of the channels, narrower than a row of a list,
    /// gives the name two lines before it shrinks it (0.9.12).
    var nameLines = 1
    /// A television is read from the sofa; a Mac shows the same row at
    /// the size of its window.
    private var k: CGFloat { Self.k }
    private static var k: CGFloat {
        1.3 * Desk.scale
    }
    /// The height of a row whose name stands on one line: a list shows whole
    /// rows by it.
    static var height: CGFloat { 64 * k }
    /// Secondary text keeps a size that is read from a sofa.
    private var small: CGFloat {
        Desk.tv(18)
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 16 * k, style: .continuous)
        HStack(spacing: 12 * k) {
            ArtworkView(url: item.logoURL, fit: true, size: .logo) {
                Image(systemName: "tv").font(.system(size: 20 * k)).foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .padding(5 * k).frame(width: 46 * k, height: 46 * k)
            .background(.white.opacity(0.09), in: RoundedRectangle(cornerRadius: 11 * k, style: .continuous))
            .clipped()
            VStack(alignment: .leading, spacing: 3 * k) {
                // Names of a playlist are long, and differ by their end: a
                // number, a mark of quality. They shrink before they are cut.
                Text(item.name).font(.system(size: 17 * k, weight: .semibold)).lineLimit(nameLines).minimumScaleFactor(0.78)
                    .fixedSize(horizontal: false, vertical: nameLines > 1)
                Text(item.group).font(.system(size: small)).foregroundStyle(.secondary).lineLimit(1)
            }.frame(maxWidth: .infinity, alignment: .leading)
            if favorite { Image(systemName: "star.fill").font(.system(size: 12 * k)).foregroundStyle(.yellow) }
            if let days = item.catchupDays {
                LiveTVCatchupMark(days: days, size: small * 0.9).foregroundStyle(highlighted ? Color.white.opacity(0.9) : Color.secondary)
            }
            Text(verbatim: String(item.shownNumber(place: number))).font(.system(size: small, weight: .medium).monospacedDigit())
                .foregroundStyle(highlighted ? Color.white.opacity(0.9) : Color.secondary)
        }
        .padding(.horizontal, 12 * k).padding(.vertical, 9 * k)
        .frame(maxWidth: .infinity, minHeight: 64 * k, alignment: .leading)
        #if os(tvOS)
        // The plate and the ring of the focus are drawn once, then shown
        // or hidden: a colour or a width that changes is drawn again for
        // every picture of its animation, and a remote runs down a list.
        .background(shape.fill(accent.opacity(0.34)).opacity(highlighted ? 1 : 0))
        .background(Color.black.opacity(0.28), in: shape)
        .overlay { shape.strokeBorder(Color.white.opacity(0.10), lineWidth: 0.8).allowsHitTesting(false) }
        .overlay { shape.strokeBorder(.selectionFrame, lineWidth: FluxSelection.line).opacity(highlighted ? 1 : 0).allowsHitTesting(false) }
        .overlay { FluxFocusShine().clipShape(shape) }
        .contentShape(shape)
        // The row under the remote grows a little, follows the thumb, and
        // the light on it runs with it.
        .fluxFocusLean(highlighted, grow: 1.04, angle: 2, shift: 5)
        #else
        .background(highlighted ? accent.opacity(0.26) : Color.black.opacity(0.28), in: shape)
        .overlay {
            shape.strokeBorder(FluxSelection.frame(highlighted, otherwise: Color.white.opacity(0.10)), lineWidth: highlighted ? FluxSelection.line : 0.8)
                .allowsHitTesting(false)
        }
        .contentShape(shape)
        .scaleEffect(highlighted && !reduceMotion ? 1.045 : 1)
        // The rows left alone draw no blur: a list shows dozens of them.
        .shadow(color: .black.opacity(highlighted ? 0.38 : 0), radius: highlighted ? 12 : 0, x: 0, y: highlighted ? 8 : 0)
        #endif
    }
}

/// A channel of the television in tiles (0.9.18), as Canal+ shows them: its
/// picture in 16:9 — its logo on a dark plate, then its live preview once
/// the selection rests on it — and beneath, in light type, its name and its
/// group. "comme canal+ chaque chaine a sa vignette aperçu video qui demarre
/// quand on est dessus … la vignette selectionné grandit comme on a fait sur
/// le dock" (David, 28/11). The tile under the remote grows over its
/// neighbours, leans with the thumb, and the light runs over its picture.
struct LiveTVChannelTile: View {
    let item: IPTVItem
    let number: Int
    let favorite: Bool
    let highlighted: Bool
    let accent: Color
    /// The width of the tile and of its picture (`DeskChannelTiles`).
    let width: CGFloat
    /// The single preview of the screen: only the tile it belongs to shows it.
    let preview: LiveTVPreviewController?

    static var radius: CGFloat { Desk.tv(12) }
    private static var nameSize: CGFloat { Desk.tv(17) }
    private static var groupSize: CGFloat { Desk.tv(14) }
    private static var nameHeight: CGFloat { nameSize * 1.25 }
    private static var groupHeight: CGFloat { groupSize * 1.25 }
    private static var gap: CGFloat { Desk.tv(5) }
    /// The lines beneath the picture, their gap above included: what
    /// `DeskChannelTiles` adds to the height of a picture. The actual text
    /// frames use these same heights, independent of platform font metrics.
    static var captionHeight: CGFloat { gap + nameHeight + Desk.tv(1) + groupHeight }
    /// What the tile under the remote covers of each of its neighbours: half
    /// of what it gains and its frame, beyond the gap between two tiles.
    static func captionInset(width: CGFloat) -> CGFloat { width * (Desk.liveSelectionScale - 1) / 2 + Desk.tv(6) }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Self.radius, style: .continuous)
        VStack(alignment: .leading, spacing: 0) {
            ZStack(alignment: .topLeading) {
                LinearGradient(colors: [Color(red: 0.10, green: 0.12, blue: 0.16), Color(red: 0.04, green: 0.05, blue: 0.07)],
                               startPoint: .top, endPoint: .bottom)
                ArtworkView(url: item.logoURL, fit: true, size: .logo) {
                    Image(systemName: "tv").font(.system(size: Desk.tv(30), weight: .light)).foregroundStyle(.white.opacity(0.45))
                }
                .frame(width: width * 0.48, height: width * 9 / 16 * 0.5)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                if let preview { LiveTVTilePreview(preview: preview, itemID: item.id) }
                HStack(spacing: Desk.tv(5)) {
                    Text(verbatim: String(item.shownNumber(place: number))).font(.system(size: Desk.tv(13), weight: .medium).monospacedDigit())
                    if favorite { Image(systemName: "star.fill").font(.system(size: Desk.tv(11))).foregroundStyle(.yellow) }
                    if let days = item.catchupDays { LiveTVCatchupMark(days: days, size: Desk.tv(12)) }
                }
                .foregroundStyle(.white.opacity(0.85))
                .padding(.horizontal, Desk.tv(7)).padding(.vertical, Desk.tv(3))
                .background(.black.opacity(0.55), in: Capsule())
                .padding(Desk.tv(8))
            }
            .frame(width: width, height: width * 9 / 16)
            .clipShape(shape)
            .overlay { shape.strokeBorder(Color.white.opacity(0.10), lineWidth: 0.8).allowsHitTesting(false) }
            // The tile under the remote grows over its neighbours, by what
            // `captionInset` keeps clear at the sides of their names: it
            // covered their first letter (captures of the 2/12, "aucune
            // collision de quoique ce soit", David).
            Text(item.name)
                .font(.system(size: Self.nameSize, weight: highlighted ? .semibold : .medium))
                .foregroundStyle(.white.opacity(highlighted ? 1 : 0.88))
                .lineLimit(1).minimumScaleFactor(0.8)
                .frame(height: Self.nameHeight, alignment: .leading)
                .padding(.top, Self.gap).padding(.horizontal, Self.captionInset(width: width))
            Text(item.group)
                .font(.system(size: Self.groupSize))
                .foregroundStyle(.white.opacity(0.55))
                .lineLimit(1)
                .frame(height: Self.groupHeight, alignment: .leading)
                .padding(.top, Desk.tv(1)).padding(.horizontal, Self.captionInset(width: width))
        }
        .frame(width: width, alignment: .leading)
        .contentShape(Rectangle())
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        .background(CatalogDetailControlFrameProbe(identifier: (preview == nil ? "live-channel-" : "live-lift-") + item.id, selected: highlighted).allowsHitTesting(false))
        #endif
        .background(highlighted ? Color(red: 0.035, green: 0.045, blue: 0.065) : Color.clear, in: shape)
    }
}

/// The live preview in the picture of a tile. A tile listens only for its
/// channel to become, or to stop being, the one previewed; the tile of that
/// channel alone watches the preview itself (`LiveTVTilePreviewPicture`).
/// Every tile of the page watched it in the first draft of the 0.9.18, and
/// each change of state of the preview, four or five a press of the remote,
/// rebuilt the preview of every tile: the review of the Spark found it.
struct LiveTVTilePreview: View {
    let preview: LiveTVPreviewController
    let itemID: String
    @State private var mine: Bool

    init(preview: LiveTVPreviewController, itemID: String) {
        self.preview = preview
        self.itemID = itemID
        _mine = State(initialValue: preview.previewedItemID == itemID)
    }

    var body: some View {
        Color.clear
            .overlay { if mine { LiveTVTilePreviewPicture(preview: preview, itemID: itemID) } }
            // Only a change of the answer reaches the tile: the other tiles
            // of the page are not told of a preview that is not theirs.
            .onReceive(preview.$previewedItemID.map { [itemID] in $0 == itemID }.removeDuplicates()) { now in
                if mine != now { mine = now }
            }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// The preview in the tile whose channel is previewed: the one view of the
/// page that each change of state of the preview rebuilds.
private struct LiveTVTilePreviewPicture: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ObservedObject var preview: LiveTVPreviewController
    let itemID: String

    var body: some View {
        // Asked again here: the tile may learn a beat late that the preview
        // has moved on.
        let mine = preview.previewedItemID == itemID
        let playing = mine && preview.phase == .playing
        ZStack(alignment: .bottomLeading) {
            if mine, let player = preview.player {
                LiveTVNativePreview(player: player).opacity(playing ? 1 : 0)
            }
            #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
            if mine, preview.engine == .vlc {
                LiveTVPreviewVLCRepresentable(controller: preview).opacity(playing ? 1 : 0)
            }
            #endif
            if mine && preview.phase == .loading {
                ProgressView().controlSize(.small).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                    .padding(Desk.tv(8))
            }
            if playing {
                HStack(spacing: Desk.tv(4)) {
                    Circle().fill(.red).frame(width: Desk.tv(6), height: Desk.tv(6))
                    Text("EN DIRECT").font(.system(size: Desk.tv(11), weight: .bold)).tracking(0.6)
                }
                .foregroundStyle(.white)
                .padding(.horizontal, Desk.tv(7)).padding(.vertical, Desk.tv(4))
                .background(.black.opacity(0.6), in: Capsule())
                .padding(Desk.tv(8))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.25), value: playing)
    }
}

/// What depends on the preview of a channel, read here so that the screen
/// around it is not rebuilt each time that preview changes state.
struct LiveTVPreviewObserver<Content: View>: View {
    @ObservedObject var preview: LiveTVPreviewController
    @ViewBuilder let content: (LiveTVPreviewController) -> Content

    var body: some View { content(preview) }
}

struct LiveTVPreviewScreen: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ObservedObject var preview: LiveTVPreviewController
    let item: IPTVItem
    let delay: LiveTVPreviewDelay
    let automatic: Bool
    /// The desk shows the preview as the main picture of its column.
    var large = false

    private var displayedPhase: LiveTVPreviewController.Phase {
        preview.previewedItemID == item.id ? preview.phase : .idle
    }

    private var showPlaceholder: Bool {
        #if os(tvOS)
        displayedPhase != .playing
        #else
        true
        #endif
    }

    var body: some View {
        ZStack {
            LinearGradient(colors: [Color(red: 0.08, green: 0.12, blue: 0.18), .black.opacity(0.55)], startPoint: .topLeading, endPoint: .bottomTrailing)
            if showPlaceholder {
                GeometryReader { geometry in
                    VStack(spacing: geometry.size.height < 100 ? 4 : 10) {
                        ArtworkView(url: item.logoURL, fit: true) {
                            Image(systemName: "tv").font(.title2).foregroundStyle(.secondary)
                        }
                        #if os(tvOS)
                        .frame(width: geometry.size.width * 0.66, height: geometry.size.height * 0.56)
                        #else
                        .frame(width: large ? min(210, geometry.size.width * 0.4) : min(78, geometry.size.width * 0.5),
                               height: large ? min(140, geometry.size.height * 0.4) : min(64, geometry.size.height * 0.5))
                        #endif
                        if displayedPhase == .loading { ProgressView().controlSize(.small) }
                        else if geometry.size.height >= 100 {
                            #if os(tvOS)
                            Text(status).font(.system(size: 18, weight: .medium)).foregroundStyle(.white.opacity(0.7)).multilineTextAlignment(.center).lineLimit(2)
                            #else
                            Text(status).font(large ? .callout : .caption).foregroundStyle(.secondary).multilineTextAlignment(.center).lineLimit(2)
                            #endif
                        }
                    }
                    .padding(geometry.size.height < 100 ? 4 : 14)
                    .frame(width: geometry.size.width, height: geometry.size.height)
                }
            }
            if preview.previewedItemID == item.id, let player = preview.player {
                LiveTVNativePreview(player: player)
                    .opacity(displayedPhase == .playing ? 1 : 0)
                    .animation(reduceMotion ? nil : .easeOut(duration: 0.25), value: displayedPhase == .playing)
            }
            #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
            if preview.previewedItemID == item.id, preview.engine == .vlc {
                LiveTVPreviewVLCRepresentable(controller: preview)
                    .opacity(displayedPhase == .playing ? 1 : 0)
                    .animation(reduceMotion ? nil : .easeOut(duration: 0.25), value: displayedPhase == .playing)
            }
            #endif
            #if os(tvOS)
            if displayedPhase == .playing {
                VStack {
                    Spacer()
                    HStack {
                        Label("EN DIRECT", systemImage: "circle.fill")
                            .font(.system(size: 15, weight: .bold)).tracking(0.5)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 10).padding(.vertical, 7)
                            .background(.black.opacity(0.72), in: Capsule())
                        Spacer(minLength: 0)
                    }
                }.padding(13)
            }
            #endif
        }
        .aspectRatio(16.0 / 9.0, contentMode: .fit)
        .clipShape(RoundedRectangle(cornerRadius: 20))
        .overlay {
            RoundedRectangle(cornerRadius: 20).strokeBorder(.white.opacity(0.30), lineWidth: 1).allowsHitTesting(false)
        }
        #if !os(tvOS)
        .shadow(color: .black.opacity(0.45), radius: 20, x: 0, y: 12)
        // The picture settles into place when the channel starts.
        .scaleEffect(large && displayedPhase != .playing && !reduceMotion ? 0.985 : 1)
        .animation(reduceMotion ? nil : .spring(response: 0.34, dampingFraction: 0.72), value: displayedPhase == .playing)
        #endif
        .allowsHitTesting(false).accessibilityHidden(true)
    }
    private var status: LocalizedStringKey {
        if !automatic { return "Aperçu automatique désactivé" }
        switch displayedPhase {
        case .idle, .waiting: return "Aperçu après \(Text(LocalizedStringKey(delay.title)))"
        case .loading: return "Ouverture de la chaîne…"
        case .playing: return "En direct"
        case .failed: return "Aperçu indisponible. Vous pouvez ouvrir la chaîne."
        }
    }
}

#if os(macOS)
@MainActor private final class LiveTVLayerView: NSView {
    let picture = PlayerPicture(AVPlayerLayer())
    override init(frame: CGRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.addSublayer(picture.layer)
    }
    required init?(coder: NSCoder) { fatalError("init(coder:) is unavailable") }
    override func layout() {
        super.layout()
        CATransaction.begin(); CATransaction.setDisableActions(true)
        picture.layer.frame = bounds
        CATransaction.commit()
    }
}
private struct LiveTVNativePreview: NSViewRepresentable {
    let player: AVPlayer
    func makeNSView(context: Context) -> LiveTVLayerView { let view = LiveTVLayerView(frame: .zero); view.picture.show(player); return view }
    func updateNSView(_ view: LiveTVLayerView, context: Context) { view.picture.show(player) }
    static func dismantleNSView(_ view: LiveTVLayerView, coordinator: ()) { view.picture.show(nil) }
}
#else
@MainActor private final class LiveTVLayerView: UIView {
    override class var layerClass: AnyClass { AVPlayerLayer.self }
    private(set) lazy var picture = PlayerPicture(layer as! AVPlayerLayer)
}
private struct LiveTVNativePreview: UIViewRepresentable {
    let player: AVPlayer
    func makeUIView(context: Context) -> LiveTVLayerView { let view = LiveTVLayerView(frame: .zero); view.picture.show(player); return view }
    func updateUIView(_ view: LiveTVLayerView, context: Context) { view.picture.show(player) }
    static func dismantleUIView(_ view: LiveTVLayerView, coordinator: ()) { view.picture.show(nil) }
}
#endif

#if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
#if os(macOS)
import VLCKit

/// The picture of the preview when VLCKit reads the channel: the same hosting
/// as the main player, VLCKit draws into its output view, and the view tells
/// the preview controller when it is on screen and large enough.
@MainActor private final class LiveTVPreviewVLCHost: NSView {
    weak var controller: LiveTVPreviewController?
    private var output: VLCVideoView?
    override init(frame: CGRect) {
        super.init(frame: frame)
        wantsLayer = true
        prepareOutput()
    }
    required init?(coder: NSCoder) { fatalError("init(coder:) is unavailable") }
    private func prepareOutput() {
        output?.removeFromSuperview()
        let view = VLCVideoView(frame: bounds)
        view.autoresizingMask = [.width, .height]
        addSubview(view)
        output = view
    }
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        connect()
    }
    override func layout() {
        super.layout()
        connect()
    }
    func connect() {
        guard let output, window != nil, bounds.width >= 32, bounds.height >= 32 else { return }
        DispatchQueue.main.async { [weak self] in self?.controller?.attachVLCSurface(output) }
    }
}
private struct LiveTVPreviewVLCRepresentable: NSViewRepresentable {
    let controller: LiveTVPreviewController
    func makeNSView(context: Context) -> LiveTVPreviewVLCHost {
        let view = LiveTVPreviewVLCHost(frame: .zero)
        view.controller = controller
        return view
    }
    func updateNSView(_ view: LiveTVPreviewVLCHost, context: Context) {
        view.controller = controller
        view.connect()
    }
}
#else
/// The picture of the preview when VLCKit reads the channel: the same hosting
/// as the main player's window view, VLCKit draws into its output view, and
/// the view tells the preview controller when it is on screen and large enough.
@MainActor private final class LiveTVPreviewVLCHost: UIView {
    weak var controller: LiveTVPreviewController?
    private var output: UIView?
    override init(frame: CGRect) {
        super.init(frame: frame)
        prepareOutput()
    }
    required init?(coder: NSCoder) { fatalError("init(coder:) is unavailable") }
    private func prepareOutput() {
        output?.removeFromSuperview()
        let view = UIView(frame: bounds)
        view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(view)
        output = view
    }
    override func didMoveToWindow() {
        super.didMoveToWindow()
        connect()
    }
    override func layoutSubviews() {
        super.layoutSubviews()
        connect()
    }
    func connect() {
        guard let output, window != nil, bounds.width >= 32, bounds.height >= 32 else { return }
        DispatchQueue.main.async { [weak self] in self?.controller?.attachVLCSurface(output) }
    }
}
private struct LiveTVPreviewVLCRepresentable: UIViewRepresentable {
    let controller: LiveTVPreviewController
    func makeUIView(context: Context) -> LiveTVPreviewVLCHost {
        let view = LiveTVPreviewVLCHost(frame: .zero)
        view.controller = controller
        return view
    }
    func updateUIView(_ view: LiveTVPreviewVLCHost, context: Context) {
        view.controller = controller
        view.connect()
    }
}
#endif
#endif

/// The colours of the column: "les filtres favoris etc jusqu'à categories,
/// differente couleur pour pas confindre titre de section, fonctions filtres
/// et les categories de chaines" (David, 3/12). A title is amber, what
/// filters or does something is turquoise on a plate of its own, a category
/// stays white. None is the colour of the selection nor that of a star.
enum DeskColumnInk {
    static let title = Color(red: 1.0, green: 0.76, blue: 0.42)
    static let function = Color(red: 0.42, green: 0.91, blue: 0.88)
}

/// A persistent action above the catalogue filters, distinct from a list.
struct LiveGuideButtonLabel: View {
    let selected: Bool
    let focused: Bool

    var body: some View {
        let shape = Capsule()
        let gold = LinearGradient(colors: [Color(red: 1, green: 0.86, blue: 0.52),
                                           Color(red: 1, green: 0.71, blue: 0.31)],
                                  startPoint: .topLeading, endPoint: .bottomTrailing)
        HStack(spacing: Desk.tv(10)) {
            Image(systemName: "calendar.day.timeline.left")
            Text(InterfaceLanguage.text("Guide TV")).lineLimit(1)
        }
        .font(LiveTVScopeLabel.font(20, .callout, .semibold))
        .frame(maxWidth: .infinity, minHeight: Desk.tv(50))
        .overlay(alignment: .trailing) {
            Image(systemName: "checkmark").font(LiveTVScopeLabel.font(15, .caption, .bold))
                .padding(.trailing, Desk.tv(16)).opacity(selected ? 1 : 0).accessibilityHidden(true)
        }
        .foregroundStyle(FluxSelection.ink(focused, otherwise: Color(red: 0.11, green: 0.09, blue: 0.05)))
        .background(FluxSelection.fill(focused, otherwise: gold), in: shape)
        .overlay { shape.strokeBorder(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false) }
        .contentShape(shape)
        #if os(tvOS)
        .focusEffectDisabled()
        #else
        .fluxFocusLift(focused, in: shape, grow: 1.03, angle: 2)
        #endif
    }
}

/// Sidebar rows use one enclosing glass surface for the category list.
struct LiveTVScopeLabel: View {
    enum Family { case function, category }

    let title: String
    let symbol: String
    var count: Int? = nil
    var family: Family = .category
    /// The list of the favourites: its star alone is yellow.
    var starred = false
    var singleLine = false
    let selected: Bool
    let focused: Bool
    let accent: Color

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Desk.tv(13))
        let own = family == .function ? DeskColumnInk.function : Color.white
        HStack(spacing: Desk.tv(8)) {
            Image(systemName: symbol).font(Self.font(18, .callout)).frame(width: Desk.tv(24))
                .foregroundStyle(starred ? AnyShapeStyle(FluxStarStyle(selected: focused)) : focused ? AnyShapeStyle(.selectionInk)
                    : AnyShapeStyle(family == .function ? own : selected ? accent : own.opacity(0.6)))
            // A function is named by the application, a category by its provider.
            (family == .function ? Text(LocalizedStringKey(title)) : Text(verbatim: title))
                .font(Self.font(20, .callout, selected ? .semibold : .regular))
                .foregroundStyle(FluxSelection.ink(focused, otherwise: own))
                .lineLimit(singleLine ? 1 : 2).minimumScaleFactor(singleLine ? 0.78 : 1)
                .frame(maxWidth: .infinity, alignment: .leading)
            if let count {
                Text("\(count)").font(Self.font(16, .caption).monospacedDigit())
                    .foregroundStyle(FluxSelection.ink(focused, otherwise: own.opacity(0.6)))
            }
        }
        .padding(.trailing, selected ? Desk.tv(22) : 0)
        .overlay(alignment: .trailing) {
            Image(systemName: "checkmark").font(Self.font(15, .caption, .bold))
                .foregroundStyle(FluxSelection.ink(focused, otherwise: family == .function ? own : accent))
                .opacity(selected ? 1 : 0)
                .accessibilityHidden(true)
        }
        .padding(.horizontal, Desk.tv(12)).padding(.vertical, Desk.tv(13))
        .background(FluxSelection.fill(focused, otherwise: family == .function ? own.opacity(selected ? 0.30 : 0.11)
                                                                               : selected ? accent.opacity(0.16) : .clear), in: shape)
        .overlay { shape.strokeBorder(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false) }
        .contentShape(shape)
        #if os(tvOS)
        .focusEffectDisabled()
        #else
        .fluxFocusLift(focused, in: shape, grow: 1.03, angle: 2)
        #endif
    }

    /// The finer lines of the column since the 0.9.18, in points of a
    /// television: "le gui est ptet un peu trop imposant et faudrait
    /// favoriser fond et jaquette … barre gauche et recherche moins epais et
    /// moins large plus compacte" (David, 28/11, photo of the films), "idem
    /// tv et serie etc". A row of one line stands 50 points high, 56 until
    /// then, the least a control of the settings keeps on the bench. A phone
    /// keeps the styles of its text.
    static func font(_ size: CGFloat, _ style: Font.TextStyle, _ weight: Font.Weight = .regular) -> Font {
        .system(size: Desk.tv(size) * DeskTextScale.shared.value, weight: weight)
    }
}
