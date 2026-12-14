import SwiftUI
import AVKit

/// What a view shows a player with. A player has its picture in one layer at a
/// time: given to another while the first still holds it, its picture may
/// stand still under its sound. The first one lets go before the next takes
/// it, and has it back when that one leaves before it does.
@MainActor final class PlayerPicture {
    let layer: AVPlayerLayer
    private weak var player: AVPlayer?

    private struct Place { weak var picture: PlayerPicture? }
    /// Those that ask for a player: the last one shows it.
    private final class Places { var all: [Place] = [] }
    private static let places = NSMapTable<AVPlayer, Places>.weakToStrongObjects()

    /// Where a player is seen at this moment.
    static func layer(showing player: AVPlayer) -> AVPlayerLayer? {
        places.object(forKey: player)?.all.last { $0.picture?.layer.player === player }?.picture?.layer
    }

    init(_ layer: AVPlayerLayer) {
        self.layer = layer
        layer.videoGravity = .resizeAspect
    }

    func show(_ next: AVPlayer?) {
        guard player !== next else { return }
        let last = player
        player = next
        if let next {
            let places = Self.places.object(forKey: next) ?? Places()
            for place in places.all where place.picture?.layer.player === next { place.picture?.layer.player = nil }
            places.all = places.all.filter { $0.picture != nil } + [Place(picture: self)]
            Self.places.setObject(places, forKey: next)
        }
        layer.player = next
        guard let last, let places = Self.places.object(forKey: last) else { return }
        places.all.removeAll { $0.picture == nil || $0.picture === self }
        if let before = places.all.last?.picture, before.layer.player !== last { before.layer.player = last }
    }
}

#if os(macOS)
import AppKit
#if FLUX_MAC_VLC
import VLCKit
#endif
private final class AVLayerView: NSView {
    let picture = PlayerPicture(AVPlayerLayer())
    override init(frame: CGRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.backgroundColor = NSColor.black.cgColor
        layer?.addSublayer(picture.layer)
    }
    required init?(coder: NSCoder) { fatalError("init(coder:) is unavailable") }
    override func layout() { super.layout(); CATransaction.begin(); CATransaction.setDisableActions(true); picture.layer.frame = bounds; CATransaction.commit() }
}
private struct NativeVideoSurface: NSViewRepresentable {
    let player: AVPlayer
    func makeNSView(context: Context) -> AVLayerView {
        let view = AVLayerView(frame: .zero)
        updateNSView(view, context: context)
        return view
    }
    func updateNSView(_ view: AVLayerView, context: Context) { view.picture.show(player) }
    static func dismantleNSView(_ view: AVLayerView, coordinator: ()) { view.picture.show(nil) }
}
#if FLUX_MAC_VLC
private final class MacVideoView: NSView, VLCOutputHost {
    weak var playback: PlaybackController?
    private var output: VLCVideoView?
    func renewVideoOutput() -> NSView {
        output?.removeFromSuperview()
        let view = VLCVideoView(frame: bounds)
        view.autoresizingMask = [.width, .height]
        addSubview(view)
        output = view
        return view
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
        DispatchQueue.main.async { [weak self] in
            if let self { self.playback?.attachVLC(self) }
        }
    }
}

private struct VLCVideoSurface: NSViewRepresentable {
    let playback: PlaybackController
    func makeNSView(context: Context) -> MacVideoView {
        let view = MacVideoView(frame: .zero)
        view.playback = playback
        return view
    }
    func updateNSView(_ view: MacVideoView, context: Context) { view.connect() }
}
#endif
#else
import UIKit
private final class AVLayerView: UIView {
    override class var layerClass: AnyClass { AVPlayerLayer.self }
    private(set) lazy var picture = PlayerPicture(layer as! AVPlayerLayer)
}
private struct NativeVideoSurface: UIViewRepresentable {
    let player: AVPlayer
    func makeUIView(context: Context) -> AVLayerView {
        let view = AVLayerView()
        view.backgroundColor = .black
        updateUIView(view, context: context)
        return view
    }
    func updateUIView(_ view: AVLayerView, context: Context) { view.picture.show(player) }
    static func dismantleUIView(_ view: AVLayerView, coordinator: ()) { view.picture.show(nil) }
}
private final class VLCWindowView: UIView, VLCOutputHost {
    weak var controller: PlaybackController?
    private var output: UIView?
    func renewVideoOutput() -> UIView {
        output?.removeFromSuperview()
        let view = UIView(frame: bounds)
        view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(view)
        output = view
        return view
    }
    override func didMoveToWindow() { super.didMoveToWindow(); connect() }
    override func layoutSubviews() { super.layoutSubviews(); connect() }
    private func connect() {
        guard window != nil, bounds.width >= 32, bounds.height >= 32 else { return }
        DispatchQueue.main.async { [weak self] in
            if let self { self.controller?.attachVLC(self) }
        }
    }
}
struct VLCVideoSurface: UIViewRepresentable {
    let playback: PlaybackController
    func makeUIView(context: Context) -> UIView {
        let view = VLCWindowView()
        view.controller = playback
        view.backgroundColor = .black
        DispatchQueue.main.async { playback.attachVLC(view) }
        return view
    }
    func updateUIView(_ view: UIView, context: Context) {
        DispatchQueue.main.async { playback.attachVLC(view) }
    }
}
#endif

/// A trailer uses its own decoder and keeps the main player's history intact.
struct TrailerVideoSurface: View {
    let player: AVPlayer
    var body: some View { NativeVideoSurface(player: player) }
}

/// The image and loading/error states only. ContentView owns one transient
/// control surface so windowed playback never draws two transport bars.
struct PlayerSurface: View {
    @ObservedObject var playback: PlaybackController
    var immersive = false
    /// The banner of the channel tells what the stream does: nothing is
    /// drawn in the middle of the picture.
    var quiet = false

    /// A black picture never stays without a word: "ecran noir infini"
    /// (David, 3/12). Under its banner, a channel that is late or sends
    /// nothing says so; one that only sends its sound says it all along. And
    /// a picture that stands still says what it waits for.
    private var word: (text: String, symbol: String?)? {
        if playback.starves { return ("La suite se fait attendre…", nil) }
        guard playback.playingItem?.kind == .live else { return nil }
        if playback.soundOnly { return ("Cette chaîne n’envoie que du son pour le moment.", "speaker.wave.2.fill") }
        guard quiet else { return nil }
        if let error = playback.playbackError { return (error, "play.slash.fill") }
        if playback.opening, let note = playback.openingNote { return (note, nil) }
        return nil
    }

    var body: some View {
        ZStack {
            Color.black
            #if os(macOS) && !FLUX_MAC_VLC
            NativeVideoSurface(player: playback.player)
            #else
            Group {
                if playback.engine == .native {
                    NativeVideoSurface(player: playback.player)
                }
                else { VLCVideoSurface(playback: playback) }
            }
            #if os(iOS)
            // Only the image extends under device cutouts. Transient commands
            // remain in the safe area in ContentView.
            .ignoresSafeArea(.container, edges: immersive ? .all : [])
            #endif
            #endif
            if playback.opening && !quiet {
                VStack(spacing: Desk.pt(10)) {
                    ProgressView()
                        #if !os(tvOS)
                        .controlSize(.large)
                        #endif
                    Text("Ouverture du flux…").font(Desk.font(.headline))
                    if let note = playback.openingNote {
                        Text(LocalizedStringKey(note)).font(Desk.font(.callout))
                    }
                    // Which engine is trying, and which of its attempts.
                    if !playback.attemptLabel.isEmpty {
                        Text(LocalizedStringKey(playback.attemptLabel)).font(Desk.font(.caption)).foregroundStyle(.white.opacity(0.7))
                    }
                }
                .foregroundStyle(.white)
                .padding(Desk.pt(22)).fluxThemedMedia(radius: Desk.pt(22))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .allowsHitTesting(false)
            }
            if let told = word {
                // Nothing to press: the bare picture keeps the remote.
                VStack(spacing: Desk.pt(10)) {
                    if let symbol = told.symbol { Image(systemName: symbol).font(Desk.font(.title2)) } else { ProgressView() }
                    Text(LocalizedStringKey(told.text)).font(Desk.font(.headline))
                        .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
                }
                .foregroundStyle(.white)
                .padding(Desk.pt(22)).frame(maxWidth: Desk.pt(440)).fluxThemedMedia(radius: Desk.pt(22))
                .padding(Desk.pt(20))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .allowsHitTesting(false)
                .accessibilityElement(children: .combine)
                .accessibilityIdentifier("player-word")
            }
            if let error = playback.playbackError, !quiet {
                VStack(spacing: Desk.pt(12)) {
                    Image(systemName: "play.slash.fill").font(Desk.font(.largeTitle))
                    if playback.playingItem?.kind == .live {
                        // What the channel does, then what the engines say of it.
                        Text(LocalizedStringKey(error)).font(Desk.font(.headline))
                            .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
                        Text(LocalizedStringKey(playback.attemptLabel)).font(Desk.font(.caption)).foregroundStyle(.white.opacity(0.72))
                            .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
                    } else {
                        Text("Impossible de lire ce flux").font(Desk.font(.headline))
                        Text(LocalizedStringKey(error)).font(Desk.font(.caption)).foregroundStyle(.white.opacity(0.72))
                            .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
                    }
                    Button("Réessayer") { playback.retry(preferred: playback.preferredEngine) }
                        .deskKey(prominent: true)
                        .accessibilityIdentifier("player-retry")
                    ForEach(playback.availableFallbacks) { item in
                        Button {
                            playback.playFallback(item.id)
                        } label: {
                            Label("Essayer \(item.name)", systemImage: "rectangle.2.swap")
                        }
                        .deskKey(prominent: false)
                        .accessibilityIdentifier("player-try-version")
                    }
                    #if os(macOS)
                    if playback.externalVLCVariants.count > 1 {
                        Menu("Ouvrir dans VLC externe") {
                            ForEach(playback.externalVLCVariants) { variant in
                                Button(variant.title) { playback.openExternalVLC(variantID: variant.id) }
                            }
                        }
                        .buttonStyle(.bordered)
                    } else if let variant = playback.externalVLCVariants.first {
                        Button("Ouvrir dans VLC externe") { playback.openExternalVLC(variantID: variant.id) }
                            .buttonStyle(.bordered)
                    }
                    #endif
                }
                .foregroundStyle(.white)
                .padding(Desk.pt(20)).frame(maxWidth: Desk.pt(440)).fluxWindow(radius: Desk.pt(22))
                .padding(Desk.pt(20))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
    }
}
