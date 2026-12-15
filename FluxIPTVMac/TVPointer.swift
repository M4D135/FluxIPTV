import SwiftUI

#if os(tvOS)
import UIKit
import UIKit.UIGestureRecognizerSubclass

// MARK: - The pointer of a television
//
// "un mode pointeur souris avec la télécommande appletv pavé tactile, faut
// pouvoir choisir mode classique ou mode souris, soit dans option soit un
// système facile pour basculer, voire les deux" (David, 27/11).
//
// The screens of a television stand inside a controller of their own. In
// the mode « Souris » it draws a pointer over them that follows the thumb on
// the touch surface, and hands the focus of tvOS to the control under it:
// that control shows itself as the remote shows it, and the click of the
// remote presses it, as a click presses it in the mode « Classique ». The
// swipes no longer go from one control to the next; a press of the arrows
// still does, and the pointer goes along. Play/Pause held down goes from one
// mode to the other.

/// What the screens share with the pointer.
@MainActor final class FluxPointerState {
    static let shared = FluxPointerState()
    /// Something under the screen takes the thumb itself: the picture.
    var suspended = false {
        didSet { if suspended != oldValue { controller?.refresh() } }
    }
    /// Whether the pointer is the remote now.
    var active: Bool { controller?.pointerActive ?? false }

    /// What a slide of the thumb does over the bare picture of a channel, in
    /// either mode; nil where the slides are those of tvOS (`ZapSlide`).
    var zapSlide: ((ZapSlideMeter.Verdict) -> Void)? {
        didSet { if (zapSlide == nil) != (oldValue == nil) { controller?.refresh() } }
    }
    /// Whether a move command comes from a slide that the meter judges: tvOS
    /// sends the same one for a press of an arrow and for the least slide,
    /// and a thumb laid on the remote changed channel.
    func judgesSlide(_ direction: MoveCommandDirection) -> Bool {
        guard let act = zapSlide, direction == .up || direction == .down, let controller, controller.thumbSlides else { return false }
        // The press that follows a slide may be told here before the watch of
        // the arrows has seen it: it changes channel all the same.
        controller.onceArrowIsDown { act(direction == .up ? .up : .down) }
        return true
    }

    /// The controllers of the pointer on screen, the last one above the
    /// others: a panel that covers the whole screen brings its own, as the
    /// studio does.
    private var controllers: [WeakController] = []
    private struct WeakController { weak var value: FluxPointerController? }
    /// The pointer of the panel on top, or of the screens.
    var controller: FluxPointerController? { controllers.last { $0.value != nil }?.value }

    /// Runs `act` once the lists have said where their titles stand.
    func whenFramesAreKnown(_ act: @escaping () -> Void) {
        guard let controller else { act(); return }
        controller.whenFramesAreKnown(act)
    }

    /// One pointer belongs to the window, including panels with their own
    /// hosting controller. Opening or closing one keeps the point the user
    /// left; a newly mounted panel must not start at the centre of the TV.
    fileprivate var positionInWindow: CGPoint?

    fileprivate func enter(_ controller: FluxPointerController) {
        controllers.removeAll { $0.value == nil || $0.value === controller }
        controllers.append(WeakController(value: controller))
    }

    fileprivate func leave(_ controller: FluxPointerController) {
        controllers.removeAll { $0.value == nil || $0.value === controller }
        if controllers.isEmpty { cancelPlayPause(); watchesPlayPause = false }
    }

    @discardableResult func mappedNavigation(_ action: RemoteKeyAction) -> Bool {
        controller?.mappedNavigation(action) ?? false
    }

    /// The control the pointer is handing the focus to, and when. A screen
    /// that sends the remote entering a column to the row chosen there
    /// leaves it where the pointer rests.
    fileprivate var pointing: (id: String, at: TimeInterval)?

    /// Whether the pointer has just asked the focus for the control `id`.
    func isPointing(at id: String) -> Bool {
        guard let pointing else { return false }
        return pointing.id == id && ProcessInfo.processInfo.systemUptime - pointing.at < 0.6
    }

    /// A screen moved its own selection, which the pointer may rest on.
    func selectionMoved() { controller?.selectionMoved() }

    /// Where the last control that took the focus stands, in the points of
    /// the screen, in either mode. The strips at the edges are too thin to
    /// count: a strip that takes the remote leaves here the control it came
    /// from (`FluxScreen.crossEdge`).
    var lastFocusFrame: CGRect?
    var lastFocusHeading: UIFocusHeading = []
    /// A directional focus animation has finished on the current screen: the
    /// end control of the catalogue, once per move, for the screen that
    /// checks its own rest there (0.9.58).
    weak var catalogueRelay: FluxFocusRelay?
    var catalogueFocusSettled: (() -> Void)?
    var leaveCatalogueSearchUp: (() -> Bool)?

    /// Whether a move command moves the selection of a screen that moves
    /// its own: with the pointer, a swipe moves the pointer only, and the
    /// arrows still move the selection.
    var movesSelection: Bool { controller?.movesSelection ?? true }

    #if FLUX_CATALOG_UI_TESTING
    /// What the screen says holds the remote, for a bench.
    var benchFocus: String?
    /// What a bench reads: the bubbles shown, the controls a sweep crossed.
    fileprivate var toasts = 0
    fileprivate var trace: [String] = []
    /// Requests of the focus the pointer made.
    fileprivate var asked = 0
    fileprivate var swept = false

    /// Every pointer on screen says the same: a bench finds whichever.
    fileprivate func report() {
        for entry in controllers { entry.value?.report() }
    }
    #endif

    // MARK: Lecture/Pause, pressed or held
    //
    // Held down, Lecture/Pause changes the mode; pressed, it does what the
    // screen gives it. SwiftUI hands the press over as the key goes down,
    // before anyone knows whether it will be held: while the hold can change
    // the mode, the press waits for the key to rise, and a hold drops it.

    /// The controller watches the key: the hold can change the mode.
    fileprivate(set) var watchesPlayPause = false
    private var playPauseDown = false
    private var playPauseHeld = false
    /// When the key last rose, and whether it had been held.
    private var playPauseRose: TimeInterval = -1
    private var playPauseRoseHeld = false
    private var pendingPlayPause: (() -> Void)?
    private var pendingFallback: Task<Void, Never>?

    /// What a press of Lecture/Pause does in the screens.
    func playPause(_ action: @escaping () -> Void) {
        guard !FluxRemoteKeys.shared.ownsNativePress("remote.playPause") else { return }
        guard watchesPlayPause else { action(); return }
        if playPauseDown {
            if !playPauseHeld { wait(action) }
            return
        }
        // The key has just risen: SwiftUI spoke after it.
        if ProcessInfo.processInfo.systemUptime - playPauseRose < 0.35 {
            if !playPauseRoseHeld { action() }
            return
        }
        // SwiftUI spoke before the controller saw the key go down.
        wait(action)
    }

    private func wait(_ action: @escaping () -> Void) {
        pendingPlayPause = action
        pendingFallback?.cancel()
        pendingFallback = Task { @MainActor [weak self] in
            // A key that never says it rose does not lose its press.
            try? await Task.sleep(nanoseconds: UInt64((FluxRemoteMode.holdDuration + 0.4) * 1_000_000_000))
            guard !Task.isCancelled, let self, !self.playPauseHeld else { return }
            self.flushPlayPause()
        }
    }

    private func flushPlayPause() {
        pendingFallback?.cancel()
        pendingFallback = nil
        let action = pendingPlayPause
        pendingPlayPause = nil
        action?()
    }

    fileprivate func playPauseWentDown() {
        playPauseDown = true
        playPauseHeld = false
    }

    fileprivate func playPauseWasHeld() {
        playPauseHeld = true
        pendingPlayPause = nil
        pendingFallback?.cancel()
        pendingFallback = nil
    }

    fileprivate func playPauseWentUp() {
        guard playPauseDown else { return }
        playPauseDown = false
        playPauseRose = ProcessInfo.processInfo.systemUptime
        playPauseRoseHeld = playPauseHeld
        if playPauseHeld { pendingPlayPause = nil } else { flushPlayPause() }
        playPauseHeld = false
    }

    fileprivate func cancelPlayPause() {
        pendingFallback?.cancel()
        pendingFallback = nil
        pendingPlayPause = nil
        if playPauseDown {
            playPauseRose = ProcessInfo.processInfo.systemUptime
            playPauseRoseHeld = true
        }
        playPauseDown = false
        playPauseHeld = false
    }

    fileprivate func stopWatchingPlayPause() {
        watchesPlayPause = false
        playPauseDown = false
        playPauseHeld = false
        flushPlayPause()
    }
}

// MARK: - What the pointer can rest on
//
// UIKit lists the controls of SwiftUI as focus items, with their frames, but
// a request of UIKit does not give them the focus (tvOS 27.2, bench of the
// 0.9.4: 43 requests, none granted): SwiftUI keeps the focus where its own
// focus state says. Each control therefore says where it stands and how its
// screen gives it the focus, as the screens do it themselves.

/// The controls of the screens, as they stand on the screen.
@MainActor final class FluxPointerTargets {
    static let shared = FluxPointerTargets()

    struct Target {
        let id: String
        /// What its list shows of it.
        var frame: CGRect
        /// The whole of it, part of which a list may hide.
        var full: CGRect
        /// The pointer whose screens hold the control.
        let layer: UUID
        /// Gives the focus to the control, through the focus state of its screen.
        let focus: (_ again: Bool) -> Void
        /// For a place that is no control: whether its screen has selected
        /// it. A control says nothing: it has the focus or not.
        let holds: (() -> Bool)?
        var activate: (() -> Void)? = nil
    }

    /// By control on screen: two controls may share an identifier, as the
    /// icon of a destination on the home screen and in the bar.
    private var targets: [UUID: Target] = [:]
    private var navigationTargets: [UUID: Target] = [:]
    /// The identifier that holds the focus now, as the screen says. The
    /// pointer then knows that the control under it took the focus.
    var focusedID: String? {
        didSet { if focusedID != oldValue { FluxPointerState.shared.controller?.focusMoved() } }
    }

    var count: Int { targets.count }

    func set(_ token: UUID, _ target: Target) {
        navigationTargets[token] = target
        if !target.frame.isNull && target.frame.width > 12 && target.frame.height > 12 { targets[token] = target }
        else { targets[token] = nil }
    }
    func remove(_ token: UUID) { targets[token] = nil; navigationTargets[token] = nil }
    func navigationTargets(in layer: UUID) -> [Target] { navigationTargets.values.filter { $0.layer == layer } }

    /// The controls of one pointer's screens.
    func targets(in layer: UUID) -> [Target] { targets.values.filter { $0.layer == layer } }

    func target(id: String, in layer: UUID) -> Target? {
        targets.values.first { $0.layer == layer && $0.id == id }
    }

    // Synchronous picking never calls a control. Reuse geometry, not closures.
    private var pickFrames: [CGRect] = []
    private var pickTokens: [UUID] = []

    func target(at point: CGPoint, tolerance: Double, in layer: UUID, wholeIn list: CGRect? = nil) -> Target? {
        defer {
            pickFrames.removeAll(keepingCapacity: pickFrames.capacity <= 512)
            pickTokens.removeAll(keepingCapacity: pickTokens.capacity <= 512)
        }
        for (token, target) in targets where target.layer == layer {
            let frame = target.frame
            if let list {
                guard list.contains(CGPoint(x: frame.midX, y: frame.midY)),
                      target.full.width - frame.width <= 4, target.full.height - frame.height <= 4 else { continue }
            }
            pickFrames.append(frame)
            pickTokens.append(token)
        }
        guard let index = FluxPointerTarget.pick(point, frames: pickFrames, tolerance: tolerance) else { return nil }
        return targets[pickTokens[index]]
    }

    /// A page that the pointer scrolls by pushing its edges (`fluxPointerPage`),
    /// or a list that scrolls under it (`fluxPointerList`).
    struct Page {
        /// What shows of it, on the screen.
        let frame: CGRect
        let layer: UUID
        /// The scroll view that SwiftUI draws it in.
        weak var scroll: UIScrollView?
        /// A list: over it the pointer becomes a scroll pointer.
        var list = false
        var horizontal = false
    }

    private var pages: [UUID: Page] = [:]

    func setPage(_ token: UUID, _ page: Page) {
        let changed = pages[token]?.horizontal != page.horizontal
        pages[token] = page
        if changed { FluxPointerState.shared.controller?.railAxisChanged(token, horizontal: page.horizontal) }
    }
    func removePage(_ token: UUID) { pages[token] = nil }

    func pages(in layer: UUID) -> [Page] { pages.values.filter { $0.layer == layer && $0.scroll != nil && !$0.list } }

    /// The page of `layer` that shows at `point`, the innermost.
    func page(at point: CGPoint, in layer: UUID) -> Page? {
        pages.values.lazy.filter { $0.layer == layer && !$0.list && $0.scroll != nil && $0.frame.contains(point) }
            .min { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height }
    }

    /// The list of `layer` that shows at `point`, the innermost, and its token.
    func list(at point: CGPoint, in layer: UUID) -> (token: UUID, list: Page)? {
        pages.lazy.filter { $0.value.layer == layer && $0.value.list && $0.value.scroll != nil && $0.value.frame.contains(point) }
            .min { $0.value.frame.width * $0.value.frame.height < $1.value.frame.width * $1.value.frame.height }
            .map { ($0.key, $0.value) }
    }

    /// The list `token`, while it shows.
    func list(_ token: UUID) -> Page? {
        guard let page = pages[token], page.list, page.scroll != nil, !page.frame.isNull, !page.frame.isEmpty else { return nil }
        return page
    }
}

private struct FluxPointerLayerKey: EnvironmentKey {
    static var defaultValue: UUID? { nil }
}

extension EnvironmentValues {
    /// The pointer whose screens these are: a panel that covers the whole
    /// screen has its own, and the pointer of the screens under it leaves
    /// its controls alone.
    var fluxPointerLayer: UUID? {
        get { self[FluxPointerLayerKey.self] }
        set { self[FluxPointerLayerKey.self] = newValue }
    }
}

private struct FluxPointerTracksKey: EnvironmentKey {
    static let defaultValue = true
}

extension EnvironmentValues {
    /// Whether the titles and the rows of the lists say where they stand. A
    /// list that scrolls told it sixty times a second for each of them, to a
    /// pointer that only the mode « Souris » has.
    var fluxPointerTracks: Bool {
        get { self[FluxPointerTracksKey.self] }
        set { self[FluxPointerTracksKey.self] = newValue }
    }
}

private struct FluxPointerTargetModifier: ViewModifier {
    let id: String
    let focus: (_ again: Bool) -> Void
    let holds: (() -> Bool)?
    var activate: (() -> Void)? = nil
    /// Says where it stands while the pointer is the remote only.
    var quiet = false
    /// What stands under a panel is disabled: the pointer leaves it alone.
    @Environment(\.isEnabled) private var enabled
    @Environment(\.fluxPointerLayer) private var layer
    @Environment(\.fluxPointerTracks) private var tracks
    /// Its token, and its last frame, which redraw nothing as they change.
    @State private var place = Place()

    final class Place {
        let token = UUID()
        var frame = CGRect.null
        var full = CGRect.null
        var activate: (() -> Void)?

        var currentAction: (() -> Void)? {
            guard activate != nil else { return nil }
            return { [weak self] in self?.activate?() }
        }
    }

    private struct Registration: Equatable {
        let id: String
        let layer: UUID?
        let enabled: Bool
        let actionable: Bool
    }

    /// What shows of a control, and the whole of it.
    struct Frames: Equatable {
        var shown: CGRect
        var full: CGRect
        static let unknown = Frames(shown: .null, full: .null)
    }

    func body(content: Content) -> some View {
        let silent = quiet && !tracks
        // Settings can change the action without moving the button.
        let _ = (place.activate = activate)
        let registration = Registration(id: id, layer: layer, enabled: enabled && !silent, actionable: activate != nil)
        content
            .onGeometryChange(for: Frames.self) { proxy in
                silent ? .unknown : Frames(shown: Self.shownFrame(proxy), full: proxy.frame(in: .global))
            } action: { frames in
                place.frame = frames.shown
                place.full = frames.full
                record(enabled: enabled)
            }
            .onChange(of: registration, initial: true) { _, next in record(enabled: next.enabled) }
            .onDisappear { FluxPointerTargets.shared.remove(place.token) }
    }

    /// The part of the control that its list shows: a row scrolled out of
    /// its list keeps a frame, under the bar or the column, where the
    /// pointer must not find it.
    fileprivate static func shownFrame(_ proxy: GeometryProxy) -> CGRect {
        let global = proxy.frame(in: .global)
        // A rail that scrolls sideways inside a list that scrolls down: both
        // cut the control.
        var local = CGRect(origin: .zero, size: proxy.size)
        for axis in [Axis.horizontal, .vertical] {
            if let shown = proxy.bounds(of: .scrollView(axis: axis)) { local = local.intersection(shown) }
        }
        return local.isNull || local.isEmpty ? .null : local.offsetBy(dx: global.minX, dy: global.minY)
    }

    private func record(enabled: Bool) {
        let frame = place.frame
        let full = place.full.isNull ? frame : place.full
        guard enabled, let layer, !full.isNull, full.width > 12, full.height > 12 else {
            FluxPointerTargets.shared.remove(place.token)
            return
        }
        FluxPointerTargets.shared.set(place.token, .init(id: id, frame: frame, full: full,
                                                         layer: layer, focus: focus, holds: holds, activate: place.currentAction))
    }
}

extension View {
    /// The pointer of a television can rest on this control and give it the
    /// focus. After `.focused(binding, equals: id)`, never between a button
    /// and it.
    func fluxPointerTarget(_ id: String, _ binding: FocusState<String?>.Binding, quiet: Bool = false,
                           activate: (() -> Void)? = nil) -> some View {
        modifier(FluxPointerTargetModifier(id: id, focus: { again in
            if again { binding.wrappedValue = nil }
            binding.wrappedValue = id
        }, holds: nil, activate: activate, quiet: quiet))
    }

    /// The same, for a focus state of another kind: `id` names the control.
    func fluxPointerTarget<Value: Hashable>(_ value: Value, id: String, _ binding: FocusState<Value?>.Binding) -> some View {
        modifier(FluxPointerTargetModifier(id: id, focus: { again in
            // A request the system declined keeps its value: asked again,
            // it is cleared first.
            if again { binding.wrappedValue = nil }
            binding.wrappedValue = value
        }, holds: nil))
    }

    /// The same, for the one control of a focus state that is on or off.
    func fluxPointerTarget(_ id: String, _ binding: FocusState<Bool>.Binding) -> some View {
        modifier(FluxPointerTargetModifier(id: id, focus: { again in
            if again { binding.wrappedValue = false }
            binding.wrappedValue = true
        }, holds: nil))
    }

    /// A place that is no control, in a screen that moves its own
    /// selection: the pointer selects it as the arrows would, and a click
    /// presses what is selected.
    func fluxPointerTarget(_ id: String, select: @escaping () -> Void, isSelected: @escaping () -> Bool) -> some View {
        modifier(FluxPointerTargetModifier(id: id, focus: { _ in select() }, holds: isSelected))
    }

    /// The content of a page longer than the screen, inside its scroll
    /// view: pushed against the top or the bottom of what shows of it, the
    /// pointer stays there and the page scrolls (`FluxPointerScroll`).
    func fluxPointerPage() -> some View {
        modifier(FluxPointerPageModifier(list: false))
    }

    /// The content of a list that scrolls down, inside its scroll view:
    /// "sur une liste on passe sur un pointeur défilement au survol et on
    /// change le fonctionnement au survol de la zone pour haut et bas, on
    /// ressort par droite gauche de la zone" (David, 27/11). Over it, up and
    /// down scroll the list under the pointer, which keeps its height, and
    /// the row under it takes the remote; across, it goes along the row, and
    /// a pull past a side takes it out. It shows as the scroll pointer only
    /// while the list scrolls: "c jusque quand on est sur le tableau et
    /// qu'on fait haut ou bas c tout sinon pointeur" (David, 28/11).
    func fluxPointerList(horizontal: Bool = false) -> some View {
        modifier(FluxPointerPageModifier(list: true, horizontal: horizontal))
    }
}

private struct FluxPointerPageModifier: ViewModifier {
    let list: Bool
    var horizontal = false
    @Environment(\.isEnabled) private var enabled
    @Environment(\.fluxPointerLayer) private var layer
    @State private var place = Place()

    final class Place {
        let token = UUID()
        var frame = CGRect.null
        weak var scroll: UIScrollView?
    }

    func body(content: Content) -> some View {
        content
            .background {
                FluxScrollFinder { scroll in
                    place.scroll = scroll
                    record(enabled: enabled)
                }
                .allowsHitTesting(false)
            }
            .onGeometryChange(for: CGRect.self) { FluxPointerTargetModifier.shownFrame($0) } action: { frame in
                place.frame = frame
                record(enabled: enabled)
            }
            .onChange(of: enabled) { _, now in record(enabled: now) }
            .onChange(of: layer, initial: true) { _, _ in record(enabled: enabled) }
            .onChange(of: list) { _, _ in record(enabled: enabled) }
            .onChange(of: horizontal) { _, _ in record(enabled: enabled) }
            .onDisappear { FluxPointerTargets.shared.removePage(place.token) }
    }

    private func record(enabled: Bool) {
        guard enabled, let layer, let scroll = place.scroll, !place.frame.isNull, !place.frame.isEmpty else {
            FluxPointerTargets.shared.removePage(place.token)
            return
        }
        FluxPointerTargets.shared.setPage(place.token, .init(frame: place.frame, layer: layer, scroll: scroll, list: list, horizontal: horizontal))
    }
}

/// The scroll view that SwiftUI draws a page in, found from inside the page.
private struct FluxScrollFinder: UIViewRepresentable {
    let found: (UIScrollView) -> Void

    func makeUIView(context: Context) -> Probe {
        let probe = Probe()
        probe.found = found
        return probe
    }

    func updateUIView(_ probe: Probe, context: Context) {
        probe.found = found
    }

    final class Probe: UIView {
        var found: ((UIScrollView) -> Void)?

        override init(frame: CGRect) {
            super.init(frame: frame)
            isUserInteractionEnabled = false
        }

        @available(*, unavailable) required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            guard window != nil else { return }
            var view = superview
            while let current = view {
                if let scroll = current as? UIScrollView {
                    found?(scroll)
                    return
                }
                view = current.superview
            }
        }
    }
}

/// The settings of the pointer, as the screens save them.
struct FluxPointerSettings: Equatable {
    var mode = FluxRemoteMode.defaultValue
    var toggles = FluxRemoteMode.toggleDefault
    var speed = FluxPointerSpeed.defaultValue
    var acceleration = FluxPointerAcceleration.defaultValue
    var size = FluxPointerSize.defaultValue
    var shape = FluxPointerShape.defaultValue
    var color = FluxPointerColor.defaultValue

    var motion: FluxPointerMotion { FluxPointerMotion(speed: speed, acceleration: acceleration) }
}

/// The screens of a television, under the controller of the pointer.
struct FluxRemoteHost<Content: View>: View {
    @FluxSetting(FluxRemoteMode.storageKey) private var mode = FluxRemoteMode.defaultValue.rawValue
    @FluxSetting(FluxRemoteMode.toggleKey) private var toggles = FluxRemoteMode.toggleDefault
    @FluxSetting(FluxPointerSpeed.storageKey) private var speed = FluxPointerSpeed.defaultValue.rawValue
    @FluxSetting(FluxPointerAcceleration.storageKey) private var acceleration = FluxPointerAcceleration.defaultValue.rawValue
    @FluxSetting(FluxPointerSize.storageKey) private var size = FluxPointerSize.defaultValue.rawValue
    @FluxSetting(FluxPointerShape.storageKey) private var shape = FluxPointerShape.defaultValue.rawValue
    @FluxSetting(FluxPointerColor.storageKey) private var color = FluxPointerColor.defaultValue.rawValue
    @Environment(\.scenePhase) private var phase
    private let content: () -> Content

    init(@ViewBuilder content: @escaping () -> Content) { self.content = content }

    private var settings: FluxPointerSettings {
        FluxPointerSettings(mode: FluxRemoteMode(rawValue: mode) ?? .defaultValue, toggles: toggles,
                            speed: FluxPointerSpeed(rawValue: speed) ?? .defaultValue,
                            acceleration: FluxPointerAcceleration(rawValue: acceleration) ?? .defaultValue,
                            size: FluxPointerSize(rawValue: size) ?? .defaultValue,
                            shape: FluxPointerShape(rawValue: shape) ?? .defaultValue,
                            color: FluxPointerColor(rawValue: color) ?? .defaultValue)
    }

    var body: some View {
        FluxPointerHost(content: content, settings: settings, phase: phase)
            .ignoresSafeArea()
            .preferredColorScheme(.dark)
    }
}

/// The phase of the scene, for screens hosted in a controller of their
/// own: the environment of the scene does not cross into it.
@MainActor final class FluxPhaseRelay: ObservableObject {
    @Published private(set) var phase: ScenePhase
    private var pendingPhase: ScenePhase?
    /// Whether the lists say where their titles stand (`fluxPointerTracks`).
    @Published var tracks = false
    init(_ phase: ScenePhase) { self.phase = phase }

    func receive(_ next: ScenePhase) {
        let deliveryScheduled = pendingPhase != nil
        guard deliveryScheduled || next != phase else { return }
        pendingPhase = next
        guard !deliveryScheduled else { return }
        // The nested hosting controller observes this object. Publishing while
        // SwiftUI is updating its parent can re-enter the layout of its child.
        DispatchQueue.main.async { [weak self] in
            guard let self, let latest = pendingPhase else { return }
            pendingPhase = nil
            if latest != phase { phase = latest }
        }
    }
}

private struct FluxPhaseRoot<Content: View>: View {
    @ObservedObject var relay: FluxPhaseRelay
    let layer: UUID
    let content: Content
    var body: some View {
        content.environment(\.scenePhase, relay.phase).environment(\.fluxPointerLayer, layer)
            .environment(\.fluxPointerTracks, relay.tracks)
            // Nothing of the environment outside comes through the controller.
            .modifier(FluxDeviceSettings())
    }
}

private struct FluxPointerHost<Content: View>: UIViewControllerRepresentable {
    let content: () -> Content
    let settings: FluxPointerSettings
    let phase: ScenePhase

    func makeUIViewController(context: Context) -> FluxPointerController {
        let relay = FluxPhaseRelay(phase)
        let layer = UUID()
        // The screens are given once: their state lives in the controller.
        // What a setting changes in them, they read themselves
        // (`FluxDeviceSettings`, `FluxProfileSettings`).
        let controller = FluxPointerController(root: AnyView(FluxPhaseRoot(relay: relay, layer: layer, content: content())),
                                               relay: relay, layer: layer)
        controller.apply(settings)
        return controller
    }

    func updateUIViewController(_ controller: FluxPointerController, context: Context) {
        controller.relay.receive(phase)
        controller.apply(settings)
    }
}

@MainActor final class FluxPointerController: UIViewController, UIGestureRecognizerDelegate {
    let relay: FluxPhaseRelay
    /// What its screens' controls name as their pointer.
    let layer: UUID
    private let screens: UIHostingController<AnyView>
    private let cursor = FluxPointerCursor()
    private let toast = FluxPointerToast()
    private var settings = FluxPointerSettings()
    private var applied = false

    /// Where the pointer is, in the points of the screen.
    private var position = CGPoint.zero
    private var hasPosition = false
    private var lastTranslation = CGPoint.zero
    private var lastHover: CFTimeInterval = 0
    private var hideTask: Task<Void, Never>?
    private var hideAfter = ContinuousClock.now
    /// The control the pointer asked the focus for: its arrival is no move
    /// of anyone else.
    private weak var requested: (any UIFocusItem)?
    /// Which directional focus animation the settle control belongs to: an
    /// animation that has been superseded no longer reports its end.
    private var focusSettleGeneration: UInt = 0
    private var pendingSearchExit = false
    /// The control the pointer asked the focus for, and when.
    private var asking: (id: String, at: CFTimeInterval)?
    private var focusRetry: Task<Void, Never>?
    /// A press of the arrows still goes from one control to the next: while
    /// an arrow is down, and for a moment after it rose.
    private var arrowDown = false
    private var arrowsUntil: TimeInterval = 0
    private var arrowsMove: Bool { arrowDown || ProcessInfo.processInfo.systemUptime < arrowsUntil }
    /// The thumb that presses an arrow rests on the surface and drifts as it
    /// presses and rises: no move of the pointer, which goes along with the
    /// focus that the arrow moves. On the photo of the table of the channels
    /// the scroll pointer stood over one channel, and the selection two rows
    /// below it ("qui pop perma", David, 28/11).
    private var arrowRose: TimeInterval = 0
    private var thumbPresses: Bool { arrowDown || ProcessInfo.processInfo.systemUptime < arrowRose + 0.3 }
    /// Over the bare picture of a channel: how far the thumb has gone, and
    /// when it last moved on the surface.
    private var zapMeter = ZapSlideMeter()
    private var slidAt: TimeInterval = -1
    /// The thumb slides on the surface, or has just left it: tvOS goes on
    /// with a quick slide for a moment.
    fileprivate var thumbSlides: Bool {
        guard !thumbPresses else { return false }
        return pan.state == .began || pan.state == .changed || (slidAt >= 0 && ProcessInfo.processInfo.systemUptime < slidAt + 1)
    }
    /// Runs `act` if the command that has just come was that of an arrow.
    fileprivate func onceArrowIsDown(_ act: @escaping () -> Void) {
        Task { @MainActor [weak self] in if self?.arrowDown == true { act() } }
    }
    /// A control has been found under the pointer: the controls of the
    /// screens can be found. Until then a click is never held back.
    private var found = false
    private var overNothing = false
    /// The arrows chose the control that has the focus: the next click is for
    /// it, wherever the pointer was left. The thumb, as soon as it moves the
    /// pointer again, gives the click back to what the pointer rests on.
    private var arrowChose = false
    /// A page the pointer pushed draws itself again before the pointer
    /// looks at what came under it.
    private var settle: Task<Void, Never>?
    private var settleAfter = ContinuousClock.now
    /// The list the pointer rides as a scroll pointer, and how far it is
    /// pulled past a side of it.
    private var rail: UUID?
    private var railMotion = FluxPointerRail()
    private var railHorizontal = false
    /// The pointer shows as the scroll pointer only while the list scrolls
    /// under the thumb, and a moment after: "pas top cet ascenseur qui pop
    /// perma la c jusque quand on est sur le tableau et qu'on fait haut ou
    /// bas c tout sinon pointeur" (David, 28/11, photo of the table of the
    /// channels). At rest on the list, and across it, it is the pointer.
    private var railScrolls = false
    /// How far the thumb has scrolled the list since it touched the surface,
    /// and moved across since the list last scrolled: a thumb that drifts a
    /// little does not change the pointer.
    private var railWay = 0.0
    private var railAcross = 0.0
    private var railScrolledAt: CFTimeInterval = 0
    private var railCalm: Task<Void, Never>?

    private lazy var pan: UIPanGestureRecognizer = {
        let pan = UIPanGestureRecognizer(target: self, action: #selector(panned(_:)))
        pan.allowedTouchTypes = [NSNumber(value: UITouch.TouchType.indirect.rawValue)]
        pan.allowedPressTypes = []
        pan.cancelsTouchesInView = false
        pan.delegate = self
        return pan
    }()
    private lazy var hold: UILongPressGestureRecognizer = {
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(held(_:)))
        hold.allowedPressTypes = [NSNumber(value: UIPress.PressType.playPause.rawValue)]
        hold.allowedTouchTypes = []
        hold.minimumPressDuration = FluxRemoteMode.holdDuration
        hold.delegate = self
        return hold
    }()
    /// When Lecture/Pause goes down and rises: a press waits for it while
    /// the hold can change the mode (`FluxPointerState.playPause`).
    private lazy var playPauseWatch: UILongPressGestureRecognizer = {
        let watch = UILongPressGestureRecognizer(target: self, action: #selector(playPauseWatched(_:)))
        watch.allowedPressTypes = [NSNumber(value: UIPress.PressType.playPause.rawValue)]
        watch.allowedTouchTypes = []
        watch.minimumPressDuration = 0
        watch.cancelsTouchesInView = false
        watch.delegate = self
        return watch
    }()
    private lazy var arrows: FluxArrowWatch = {
        let arrows = FluxArrowWatch()
        arrows.allowedPressTypes = [UIPress.PressType.upArrow, .downArrow, .leftArrow, .rightArrow,
                                   .select, .menu, .playPause]
            .map { NSNumber(value: $0.rawValue) }
        arrows.allowedTouchTypes = []
        arrows.cancelsTouchesInView = false
        arrows.delaysTouchesEnded = false
        arrows.delegate = self
        arrows.changed = { [weak self] down in
            guard let self else { return }
            arrowDown = down
            arrowsUntil = ProcessInfo.processInfo.systemUptime + 0.6
            if down { stopGlide() }
            if !down { arrowRose = ProcessInfo.processInfo.systemUptime }
        }
        arrows.interrupted = { [weak self] in
            // A click or Back may open or close a panel immediately after
            // an arrow. That transition is not another directional move.
            guard let self else { return }
            arrowDown = false
            arrowsUntil = 0
            arrowRose = 0
        }
        return arrows
    }()
    /// A click on nothing presses nothing, as a click of a mouse.
    private lazy var idleClick: UILongPressGestureRecognizer = {
        let click = UILongPressGestureRecognizer(target: self, action: #selector(idleClicked(_:)))
        click.allowedPressTypes = [NSNumber(value: UIPress.PressType.select.rawValue)]
        click.allowedTouchTypes = []
        click.minimumPressDuration = 0
        click.delegate = self
        click.isEnabled = false
        return click
    }()

    init(root: AnyView, relay: FluxPhaseRelay, layer: UUID) {
        self.relay = relay
        self.layer = layer
        screens = UIHostingController(rootView: root)
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        screens.overrideUserInterfaceStyle = .dark
        addChild(screens)
        screens.view.frame = view.bounds
        screens.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(screens.view)
        screens.didMove(toParent: self)
        cursor.alpha = 0
        view.addSubview(cursor)
        view.addSubview(toast)
        for recognizer in [pan, hold, playPauseWatch, arrows, idleClick] as [UIGestureRecognizer] { view.addGestureRecognizer(recognizer) }
        FluxPointerState.shared.enter(self)
        #if FLUX_CATALOG_UI_TESTING
        probe.frame = CGRect(x: 0, y: 0, width: 1, height: 1)
        probe.isAccessibilityElement = true
        probe.accessibilityLabel = "Pointeur"
        probe.accessibilityIdentifier = "flux-pointer-state"
        view.addSubview(probe)
        #endif
        refresh()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        // Back above the others, or above for the first time: a panel that
        // covered the screens has closed, or this one has just opened.
        FluxPointerState.shared.enter(self)
        restorePosition()
        refresh()
        #if FLUX_CATALOG_UI_TESTING
        // "pointer", or any screen with FLUX_UI_POINTER=1: a sweep of the
        // pointer, once, over whatever pointer is on top as it goes.
        let environment = ProcessInfo.processInfo.environment
        let scenario = environment["FLUX_UI_SCENARIO"] ?? ""
        guard scenario == "pointer" || scenario == "pointer-list" || environment["FLUX_UI_POINTER"] == "1",
              !FluxPointerState.shared.swept else { return }
        FluxPointerState.shared.swept = true
        Task { @MainActor in await FluxPointerController.sweep(scenario) }
        #endif
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        // Covered by a panel of its own, or closed: the pointer above, if
        // any, is the remote.
        FluxPointerState.shared.leave(self)
        stopTracking()
        hide(animated: false)
    }

    private func stopTracking() {
        leaveRail()
        cancelHover()
        arrowChose = false
        arrowDown = false
        arrowRose = 0
        arrowsUntil = 0
        idleClick.isEnabled = false
    }

    private func cancelHover() {
        settle?.cancel()
        settle = nil
        focusRetry?.cancel()
        focusRetry = nil
        asking = nil
        requested = nil
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        if !hasPosition { restorePosition() }
        position = FluxPointerMotion.clamp(position, to: view.bounds)
        rememberPosition()
        toast.place(in: view.bounds)
        cursor.place(at: position)
    }

    override var preferredFocusEnvironments: [any UIFocusEnvironment] { [screens] }

    /// The pointer is the remote: the mode is « Souris », and nothing stands
    /// over the screens that takes the thumb itself.
    var pointerActive: Bool {
        settings.mode == .pointer && !FluxPointerState.shared.suspended
            && presentedViewController == nil && screens.presentedViewController == nil
    }

    func apply(_ next: FluxPointerSettings) {
        let previous = settings
        settings = next
        restyle()
        guard applied else { applied = true; refresh(); return }
        if previous.mode != next.mode {
            if next.mode == .pointer { restorePosition() } else { leaveRail() }
            refresh()
            announce(next.mode)
        } else if previous.toggles != next.toggles {
            refresh()
        }
    }

    /// The pointer as the settings draw it, or the scroll pointer while a
    /// list scrolls under the thumb.
    private func restyle() {
        cursor.style(shape: settings.shape, color: settings.color, height: Desk.tv(CGFloat(settings.size.height)),
                     riding: rail != nil && railScrolls)
        cursor.transform = rail != nil && railScrolls && railHorizontal ? CGAffineTransform(rotationAngle: .pi / 2) : .identity
        cursor.place(at: position)
    }

    /// A bubble says the new mode, however it came: Lecture/Pause held down,
    /// or the settings, from which the mode « Souris » could not be left in
    /// 0.9.8 ("pour basculer de mode c ok standard vers souris mais pas le
    /// contraire", David, 27/11). The pointer on top speaks for all.
    private func announce(_ mode: FluxRemoteMode) {
        guard FluxPointerState.shared.controller.map({ $0 === self }) ?? true else { return }
        toast.show(InterfaceLanguage.text(mode == .pointer ? "Mode souris" : "Mode classique"), symbol: mode.symbol,
                   hint: InterfaceLanguage.text(settings.toggles ? "Maintenez Lecture/Pause pour changer" : "Réglages › Télécommande pour changer"))
        #if FLUX_CATALOG_UI_TESTING
        FluxPointerState.shared.toasts += 1
        FluxPointerState.shared.report()
        #endif
    }

    /// How many are waiting for the frames of the lists.
    private var framesAsked = 0
    private func followFrames() {
        let tracks = pointerActive || framesAsked > 0
        if relay.tracks != tracks { relay.tracks = tracks }
    }
    fileprivate func whenFramesAreKnown(_ act: @escaping () -> Void) {
        guard !pointerActive else { act(); return }
        framesAsked += 1
        followFrames()
        Task { @MainActor [weak self] in
            // One drawing tells the controls, the next one has their frames.
            try? await Task.sleep(nanoseconds: 50_000_000)
            guard let self else { return }
            if FluxPointerState.shared.controller === self { act() }
            framesAsked -= 1
            followFrames()
        }
    }

    /// The recognizers and the pointer follow the mode and what covers the
    /// screens.
    func refresh() {
        guard isViewLoaded else { return }
        let active = pointerActive
        if !active { stopTracking() }
        followFrames()
        // Over the bare picture of a channel the thumb is followed too: its
        // slide is measured, and an arrow being pressed is no slide.
        let judging = !active && FluxPointerState.shared.zapSlide != nil
        pan.isEnabled = active || judging
        arrows.isEnabled = active || judging
        hold.isEnabled = settings.toggles && !FluxPointerState.shared.suspended
        playPauseWatch.isEnabled = hold.isEnabled
        if hold.isEnabled { FluxPointerState.shared.watchesPlayPause = true }
        else if FluxPointerState.shared.watchesPlayPause { FluxPointerState.shared.stopWatchingPlayPause() }
        updateIdleClick()
        if active { show() } else { hide(animated: true) }
        #if FLUX_CATALOG_UI_TESTING
        report()
        #endif
    }

    // MARK: Focus

    override func shouldUpdateFocus(in context: UIFocusUpdateContext) -> Bool {
        guard super.shouldUpdateFocus(in: context) else { return false }
        if context.focusHeading == .up, !pointerActive, FluxPointerState.shared.controller === self,
           presentedViewController == nil, screens.presentedViewController == nil {
            if pendingSearchExit { return false }
            if FluxPointerState.shared.leaveCatalogueSearchUp?() == true {
                // UIKit can propose several destinations for one arrow before the Dock takes focus.
                pendingSearchExit = true
                DispatchQueue.main.async { [weak self] in self?.pendingSearchExit = false }
                return false
            }
        }
        // A swipe goes no longer from one control to the next: the pointer
        // goes where the thumb goes. What the screens move themselves, and
        // the arrows, still move.
        guard pointerActive, !context.focusHeading.isEmpty else { return true }
        return arrowsMove
    }

    override func didUpdateFocus(in context: UIFocusUpdateContext, with coordinator: UIFocusAnimationCoordinator) {
        super.didUpdateFocus(in: context, with: coordinator)
        FluxPointerState.shared.lastFocusHeading = context.focusHeading
        focusSettleGeneration &+= 1
        let generation = focusSettleGeneration
        if !context.focusHeading.isEmpty {
            // The end of a directional move, once: a native animation may
            // leave its list between two strips. The screen checks its rest
            // there, and only while this generation is still the current one.
            coordinator.addCoordinatedAnimations(nil) { [weak self] in
                guard let self, self.focusSettleGeneration == generation,
                      FluxPointerState.shared.controller === self,
                      FluxPointerState.shared.movesSelection else { return }
                FluxPointerState.shared.catalogueFocusSettled?()
            }
        }
        // Where the remote is, in either mode, for the edges of the screen.
        if let next = context.nextFocusedItem, let frame = frame(of: next), frame.width > 12, frame.height > 12 {
            FluxPointerState.shared.lastFocusFrame = frame
        }
        guard pointerActive, let next = context.nextFocusedItem else { return }
        // The arrows or a screen took the remote off the list the pointer
        // rides: it is a pointer again.
        if let token = rail, let frame = frame(of: next),
           !(FluxPointerTargets.shared.list(token)?.frame.contains(CGPoint(x: frame.midX, y: frame.midY)) ?? false) {
            leaveRail()
        }
        if let requested, requested === next {
            self.requested = nil
            overNothing = false
            updateIdleClick()
            return
        }
        if !context.focusHeading.isEmpty, arrowsMove {
            // A pending scroll must not take the selection back after the arrow.
            cancelHover()
            arrowChose = true
            overNothing = false
            updateIdleClick()
            return
        }
        guard let frame = frame(of: next) else { return }
        // The control the pointer rests on: it stays under the thumb, and
        // once it has the focus a click on it no longer waits, whichever
        // screen gave it the focus.
        if frame.insetBy(dx: -24, dy: -24).contains(position) {
            if let target = pointedTarget(), target.holds == nil, FluxPointerTarget.same(frame, target.frame) {
                overNothing = false
                asking = nil
                updateIdleClick()
            }
            return
        }
        focusMoved()
    }

    /// A remapped key uses the registered SwiftUI focus binding. The full
    /// frames include off-screen settings, so the next row can scroll into
    /// view; pointer hit testing still sees only the clipped visible frames.
    @discardableResult func mappedNavigation(_ action: RemoteKeyAction) -> Bool {
        let targets = FluxPointerTargets.shared.navigationTargets(in: layer)
        let current = targets.first(where: holds)
        if action == .select {
            guard let activate = current?.activate else { return false }
            activate(); return true
        }
        guard action.isDirection, let from = current else { return false }
        let native: RemoteAction
        switch action {
        case .up: native = .up
        case .down: native = .down
        case .left: native = .left
        case .right: native = .right
        default: return false
        }
        let choices = targets.filter { $0.id != from.id }
        let frames = Dictionary(choices.enumerated().map { (String($0.offset), $0.element.full) }, uniquingKeysWith: { first, _ in first })
        guard let id = DeskKeys.nearest(from: from.full, native, among: frames), let index = Int(id), choices.indices.contains(index) else { return false }
        let target = choices[index]
        FluxPointerState.shared.pointing = (target.id, ProcessInfo.processInfo.systemUptime)
        target.focus(false)
        return true
    }

    /// Restore the single window position when a new panel owns the
    /// pointer, and when the previous panel takes it back. The centre is
    /// only an initial position before the user's first pointer movement.
    private func restorePosition() {
        guard isViewLoaded, view.window != nil, view.bounds.width > 0, view.bounds.height > 0 else { return }
        if let kept = FluxPointerState.shared.positionInWindow {
            position = FluxPointerMotion.clamp(view.convert(kept, from: nil), to: view.bounds)
            found = true
        } else if !hasPosition {
            position = CGPoint(x: view.bounds.midX, y: view.bounds.midY)
        }
        hasPosition = true
        cursor.place(at: position)
        rememberPosition()
        #if FLUX_CATALOG_UI_TESTING
        FluxPointerState.shared.report()
        #endif
    }

    private func rememberPosition() {
        guard hasPosition, view.window != nil, FluxPointerState.shared.controller === self else { return }
        FluxPointerState.shared.positionInWindow = view.convert(position, to: nil)
    }

    /// The frame of a control, in the points of the screen.
    private func frame(of item: any UIFocusItem) -> CGRect? {
        guard let space = item.parentFocusEnvironment?.focusItemContainer?.coordinateSpace else { return nil }
        let frame = space.convert(item.frame, to: view)
        return frame.isNull || frame.isInfinite ? nil : frame
    }

    /// The controls that can take the focus near `point`, with their frames.
    private func controls(near point: CGPoint, radius: CGFloat) -> [(item: any UIFocusItem, frame: CGRect)] {
        var result: [(item: any UIFocusItem, frame: CGRect)] = []
        var seen = Set<ObjectIdentifier>()
        let probe = CGRect(x: point.x - radius, y: point.y - radius, width: radius * 2, height: radius * 2)
        func visit(_ container: any UIFocusItemContainer, depth: Int) {
            let space = container.coordinateSpace
            for item in container.focusItems(in: view.convert(probe, to: space)) {
                guard seen.insert(ObjectIdentifier(item)).inserted else { continue }
                if item.canBecomeFocused {
                    let frame = space.convert(item.frame, to: view)
                    if !frame.isNull, !frame.isInfinite, frame.width > 12, frame.height > 12 { result.append((item, frame)) }
                }
                if depth < 10, let inner = item.focusItemContainer, (inner as AnyObject) !== (container as AnyObject) {
                    visit(inner, depth: depth + 1)
                }
            }
        }
        if let root = screens.view.focusItemContainer { visit(root, depth: 0) }
        // The containers between the control that has the focus and the
        // screens may list controls that the screens do not.
        if result.isEmpty, let focused = UIFocusSystem.focusSystem(for: view)?.focusedItem {
            var environment = focused.parentFocusEnvironment
            var steps = 0
            while let current = environment, steps < 24 {
                if let container = current.focusItemContainer { visit(container, depth: 0) }
                environment = current.parentFocusEnvironment
                steps += 1
            }
        }
        return result
    }

    /// Hands the focus to the control under the pointer.
    private func hover(force: Bool = false) {
        let now = CACurrentMediaTime()
        guard force || now - lastHover >= 1.0 / 30 else { return }
        lastHover = now
        arrowChose = false
        // The controls say where they stand (`fluxPointerTarget`), and their
        // screen gives them the focus.
        if let target = pointedTarget() {
            found = true
            // Until the control has taken the focus, a click would press
            // the one that still has it: the click waits for it.
            overNothing = !holds(target)
            updateIdleClick()
            guard overNothing else { asking = nil; return }
            // Asked again after a moment: the first request was declined.
            if let asking, asking.id == target.id {
                guard now - asking.at > 0.3 else { return }
                self.asking = (target.id, now)
                FluxPointerState.shared.pointing = (target.id, ProcessInfo.processInfo.systemUptime)
                target.focus(true)
            } else {
                asking = (target.id, now)
                FluxPointerState.shared.pointing = (target.id, ProcessInfo.processInfo.systemUptime)
                target.focus(false)
            }
            // A screen that moves its own selection has moved it already.
            if target.holds?() == true {
                overNothing = false
                asking = nil
                updateIdleClick()
            } else if overNothing, asking != nil {
                retryHover()
            }
            #if FLUX_CATALOG_UI_TESTING
            FluxPointerState.shared.asked += 1
            #endif
            return
        }
        // A control that says nothing is still a control: a click on it is
        // not held back.
        let near = controls(near: position, radius: 20)
        guard let index = FluxPointerTarget.pick(position, frames: near.map(\.frame), tolerance: 14) else {
            overNothing = true
            updateIdleClick()
            return
        }
        found = true
        overNothing = false
        updateIdleClick()
        let item = near[index].item
        guard let system = UIFocusSystem.focusSystem(for: view), system.focusedItem !== item else { return }
        requested = item
        system.requestFocusUpdate(to: item)
        system.updateFocusIfNeeded()
        // Declined: a click would press the control that kept the focus.
        if system.focusedItem !== item {
            overNothing = true
            updateIdleClick()
        }
    }

    /// The thumb may stop before the control can take focus. Use one
    /// bounded wait, even while the pointer runs across several rows.
    private func retryHover() {
        guard focusRetry == nil else { return }
        focusRetry = Task { @MainActor [weak self] in
            var previous: String?
            var attempts = 0
            while !Task.isCancelled {
                do { try await Task.sleep(for: .milliseconds(320)) } catch { return }
                guard let self, !Task.isCancelled else { return }
                guard pointerActive, FluxPointerState.shared.controller === self, !arrowChose, !arrowDown,
                      glide == nil, settle == nil, let id = asking?.id, pointedTarget()?.id == id else { break }
                if previous != id { attempts = 0; previous = id }
                guard attempts < 3 else { break }
                attempts += 1
                hover(force: true)
                if asking == nil { break }
            }
            if !Task.isCancelled { self?.focusRetry = nil }
        }
    }

    /// The screen says the focus moved: perhaps to the control under the
    /// pointer, whose click no longer waits. Nothing is asked here: the
    /// screen may have moved the focus itself.
    func focusMoved() {
        guard pointerActive else { return }
        overNothing = arrowChose ? false : pointedTarget().map { !holds($0) } ?? true
        if !overNothing { asking = nil }
        updateIdleClick()
    }

    /// A selection change updates click handling at the current pointer coordinates.
    func selectionMoved() {
        guard pointerActive else { return }
        if arrowsMove { cancelHover(); arrowChose = true }
        focusMoved()
    }

    /// A swipe moves the pointer only; the arrows still move a selection.
    var movesSelection: Bool { !pointerActive || arrowsMove }

    /// Player track rows register their frames in both remote modes.
    func hasFocus(on id: String) -> Bool {
        guard let target = FluxPointerTargets.shared.target(id: id, in: layer) else { return false }
        return holds(target)
    }

    /// Whether `target` has the focus: its screen says so, or the control
    /// that has the focus stands where it stands. The screens with a focus
    /// of their own — a fiche, a panel, the settings — say nothing to the
    /// window, whose focus state then names none of them.
    private func holds(_ target: FluxPointerTargets.Target) -> Bool {
        if let holds = target.holds { return holds() }
        // A binding can echo a rejected request. Only the focused control
        // or its actual frame can confirm that a click will reach it.
        if FluxFocusLedger.shared.real == target.id { return true }
        guard let item = UIFocusSystem.focusSystem(for: view)?.focusedItem, let frame = frame(of: item) else { return false }
        return FluxPointerTarget.same(frame, target.frame)
    }

    private func updateIdleClick() {
        let block = pointerActive && found && overNothing
        if idleClick.isEnabled != block { idleClick.isEnabled = block }
    }

    // MARK: The thumb

    @objc private func panned(_ pan: UIPanGestureRecognizer) {
        guard pointerActive else { judge(pan); return }
        switch pan.state {
        case .began:
            lastTranslation = .zero
            stopGlide()
            railWay = 0
            if !thumbPresses { show() }
            fallthrough
        case .changed:
            let translation = pan.translation(in: view)
            let dx = Double(translation.x - lastTranslation.x), dy = Double(translation.y - lastTranslation.y)
            lastTranslation = translation
            guard !thumbPresses else { return }
            let velocity = pan.velocity(in: view)
            thumbMoved(dx: dx, dy: dy, velocity: Double((velocity.x * velocity.x + velocity.y * velocity.y).squareRoot()))
        case .ended, .cancelled, .failed:
            guard !thumbPresses else { return }
            // A flick up or down on a list glides it on.
            let velocity = pan.velocity(in: view)
            let axis = FluxPointerRailAxis(horizontal: railHorizontal)
            if pan.state == .ended, rail != nil, axis.isDominant(velocity) {
                let along = axis.component(velocity)
                let flick = settings.motion.move(from: .zero, dx: railHorizontal ? along : 0,
                                                  dy: railHorizontal ? 0 : along, velocity: abs(along))
                startGlide(axis.component(flick))
            }
            // A page that has just scrolled looks under the pointer itself.
            if settle == nil, glide == nil { hover(force: true) }
            show()
        default:
            break
        }
    }

    /// Over the bare picture of a channel the thumb moves no pointer: its
    /// slide changes channel when it is long and straight.
    private func judge(_ pan: UIPanGestureRecognizer) {
        let now = ProcessInfo.processInfo.systemUptime
        slidAt = now
        guard let act = FluxPointerState.shared.zapSlide, !thumbPresses else { zapMeter = ZapSlideMeter(); return }
        switch pan.state {
        case .began, .changed:
            if pan.state == .began { zapMeter = ZapSlideMeter() }
            let way = pan.translation(in: view)
            if let verdict = zapMeter.moved(x: Double(way.x), y: Double(way.y), at: now) { act(verdict) }
        default:
            let verdict = zapMeter.released()
            if pan.state == .ended, let verdict { act(verdict) }
        }
    }

    /// The thumb moved by `dx`, `dy`, at `velocity`.
    private func thumbMoved(dx: Double, dy: Double, velocity: Double) {
        arrowChose = false
        let wanted = settings.motion.move(from: position, dx: dx, dy: dy, velocity: velocity)
        if rail != nil, ride(dx: Double(wanted.x - position.x), dy: Double(wanted.y - position.y)) {
            show()
            return
        }
        // Over a list, the pointer becomes the scroll pointer.
        if let found = FluxPointerTargets.shared.list(at: FluxPointerMotion.clamp(wanted, to: view.bounds), in: layer) {
            enterRail(found.token, list: found.list.frame, at: wanted)
            show()
            return
        }
        let pushed = push(to: wanted)
        move(to: pushed.point, animated: false)
        if pushed.scrolled { pageMoved() } else if settle == nil { hover() }
        show()
    }

    // MARK: The scroll pointer

    /// The pointer comes onto a list, where it is: up and down will scroll
    /// the list under it, and the row under it takes the remote.
    private func enterRail(_ token: UUID, list: CGRect, at point: CGPoint) {
        stopGlide()
        rail = token
        railHorizontal = FluxPointerTargets.shared.list(token)?.horizontal ?? false
        railMotion = FluxPointerRail()
        railRests()
        railWay = 0
        move(to: CGPoint(x: min(list.maxX, max(list.minX, point.x)), y: min(list.maxY, max(list.minY, point.y))), animated: false)
        hover(force: true)
        #if FLUX_CATALOG_UI_TESTING
        report()
        #endif
    }

    /// The pointer leaves the list: a pointer again.
    private func leaveRail() {
        stopGlide()
        guard rail != nil else { return }
        rail = nil
        railHorizontal = false
        railMotion = FluxPointerRail()
        railScrolls = false
        railCalm?.cancel()
        railCalm = nil
        restyle()
        #if FLUX_CATALOG_UI_TESTING
        report()
        #endif
    }

    /// The thumb over the list the pointer rides: up and down scroll the
    /// list under the pointer, across moves along the row, and a pull past
    /// a side takes the pointer out. Above or below the middle of the list,
    /// up and down take the pointer toward it first; once the list has
    /// ended, on to its first or its last row. False once the list no
    /// longer shows.
    private func ride(dx: Double, dy: Double) -> Bool {
        guard let token = rail, let list = FluxPointerTargets.shared.list(token), let scroll = list.scroll else {
            leaveRail()
            return false
        }
        stopGlide()
        let axis = FluxPointerRailAxis(horizontal: list.horizontal)
        let way = axis.split(dx: dx, dy: dy)
        let approach = axis.approach(from: position, along: way.along, list: list.frame)
        let scrolled = scrollRail(scroll, horizontal: list.horizontal, by: way.along - approach)
        let step = axis.move(&railMotion, from: position, across: way.across, along: approach + scrolled.rest,
                             scrolled: scrolled.moved != 0, list: list.frame)
        // The scroll pointer while the list scrolls; the pointer once the
        // thumb goes across.
        if scrolled.moved != 0 {
            railAcross = 0
            railScrolled(scrolled.moved)
        } else if railScrolls {
            railAcross += abs(way.across)
            if railAcross >= 24 { railRests() }
        }
        if step.leaves {
            leaveRail()
            move(to: step.point, animated: true)
            // Out onto another list, it rides that one.
            if let next = FluxPointerTargets.shared.list(at: position, in: layer) {
                enterRail(next.token, list: next.list.frame, at: position)
            } else {
                hover(force: true)
            }
            return true
        }
        move(to: step.point, animated: false)
        if scrolled.moved != 0 { pageMoved() } else if settle == nil { hover() }
        return true
    }

    /// The list scrolled by `moved` under the thumb, or as it glides on: once
    /// the thumb has scrolled it a little, the scroll pointer shows, until
    /// the list has rested a moment.
    private func railScrolled(_ moved: Double) {
        guard moved != 0, moved.isFinite else { return }
        railWay += abs(moved)
        guard railScrolls || railWay >= 24 else { return }
        railScrolledAt = CACurrentMediaTime()
        guard !railScrolls else { return }
        railScrolls = true
        restyle()
        railCalm?.cancel()
        railCalm = Task { @MainActor [weak self] in
            while !Task.isCancelled {
                guard let self else { return }
                let left = self.railScrolledAt + 0.45 - CACurrentMediaTime()
                guard left > 0 else {
                    self.railRests()
                    return
                }
                try? await Task.sleep(nanoseconds: UInt64(left * 1_000_000_000) + 1_000_000)
            }
        }
    }

    /// The list rests under the thumb, or the thumb goes across: the
    /// pointer again.
    private func railRests() {
        railCalm?.cancel()
        railCalm = nil
        railAcross = 0
        guard railScrolls else { return }
        railScrolls = false
        restyle()
    }

    /// Scrolls `scroll` by `way`, down when positive, as far as it goes.
    /// What is left of the way counts only once the list had ended already:
    /// a flick that reaches the end of the list stops there.
    private func scrollRail(_ scroll: UIScrollView, horizontal: Bool = false, by way: Double) -> (moved: Double, rest: Double) {
        let inset = scroll.adjustedContentInset
        let step = FluxPointerRailAxis.scroll(offset: Double(horizontal ? scroll.contentOffset.x : scroll.contentOffset.y),
            content: Double(horizontal ? scroll.contentSize.width : scroll.contentSize.height),
            viewport: Double(horizontal ? scroll.bounds.width : scroll.bounds.height),
            leading: Double(horizontal ? inset.left : inset.top), trailing: Double(horizontal ? inset.right : inset.bottom), by: way)
        let target = horizontal ? CGPoint(x: CGFloat(step.offset), y: scroll.contentOffset.y)
                                : CGPoint(x: scroll.contentOffset.x, y: CGFloat(step.offset))
        if target != scroll.contentOffset { scroll.setContentOffset(target, animated: false) }
        return (step.moved, step.rest)
    }

    fileprivate func railAxisChanged(_ token: UUID, horizontal: Bool) {
        guard rail == token, railHorizontal != horizontal else { return }
        stopGlide(); railHorizontal = horizontal; railMotion = FluxPointerRail()
        railRests(); restyle()
    }

    /// On the list the pointer rides, the control under it, or the nearest
    /// that the list shows whole: a row cut by the top or the bottom of the
    /// list is not the one the scroll pointer stands for.
    private func railTarget() -> FluxPointerTargets.Target? {
        guard let token = rail, let list = FluxPointerTargets.shared.list(token) else { return nil }
        return FluxPointerTargets.shared.target(at: position, tolerance: 60, in: layer, wholeIn: list.frame)
    }

    /// What the pointer stands for: on a list, its row; elsewhere, the
    /// control under it.
    private func pointedTarget() -> FluxPointerTargets.Target? {
        railTarget() ?? FluxPointerTargets.shared.target(at: position, tolerance: 14, in: layer)
    }

    // A flick up or down glides the list on, slower and slower, as a list of
    // the system does; the thumb that touches the surface again stops it.
    private var glide: CADisplayLink?
    private var glideSpeed = 0.0
    private var glideClock: CFTimeInterval = 0

    private func startGlide(_ speed: Double) {
        stopGlide()
        guard rail != nil, speed.isFinite, abs(speed) > 500 else { return }
        glideSpeed = speed
        glideClock = CACurrentMediaTime()
        let proxy = FluxDisplayLinkProxy()
        proxy.owner = self
        let link = CADisplayLink(target: proxy, selector: #selector(FluxDisplayLinkProxy.tick(_:)))
        link.add(to: .main, forMode: .common)
        glide = link
    }

    private func stopGlide() {
        glide?.invalidate()
        glide = nil
        glideSpeed = 0
    }

    fileprivate func glided() {
        guard pointerActive, FluxPointerState.shared.controller === self,
              let token = rail, let list = FluxPointerTargets.shared.list(token), let scroll = list.scroll else {
            leaveRail()
            return
        }
        let now = CACurrentMediaTime()
        let elapsed = min(0.05, max(0, now - glideClock))
        glideClock = now
        let scrolled = scrollRail(scroll, horizontal: list.horizontal, by: glideSpeed * elapsed)
        glideSpeed *= pow(0.995, elapsed * 1000)
        if scrolled.moved != 0 {
            railScrolled(scrolled.moved)
            pageMoved()
        }
        if abs(glideSpeed) < 60 || scrolled.moved == 0 {
            stopGlide()
            // At the end of a list nothing scrolls: the pointer looks under
            // itself, as after any other move of the thumb.
            if settle == nil { hover(force: true) }
        }
        show()
    }

    /// The thumb takes the pointer to `wanted`: against the edge of a page
    /// that goes on beyond it, the page scrolls by the rest of the way.
    private func push(to wanted: CGPoint) -> (point: CGPoint, scrolled: Bool) {
        let margin = CGFloat(FluxPointerScroll.margin)
        guard let page = FluxPointerTargets.shared.page(at: position, in: layer), let scroll = page.scroll,
              wanted.y > page.frame.maxY - margin || wanted.y < page.frame.minY + margin else { return (wanted, false) }
        let inset = scroll.adjustedContentInset
        let offset = scroll.contentOffset.y
        let above = Double(offset + inset.top)
        let below = Double(scroll.contentSize.height + inset.bottom - scroll.bounds.height - offset)
        let push = FluxPointerScroll.push(from: position, to: wanted, page: page.frame, above: max(0, above), below: max(0, below))
        guard push.scroll != 0 else { return (push.point, false) }
        scroll.setContentOffset(CGPoint(x: scroll.contentOffset.x, y: offset + CGFloat(push.scroll)), animated: false)
        return (push.point, true)
    }

    /// The page moved under the pointer: what it rested on went with it,
    /// and a click waits until the pointer has looked again, once the page
    /// has drawn itself where it now stands.
    private func pageMoved() {
        overNothing = true
        asking = nil
        updateIdleClick()
        settleAfter = ContinuousClock.now + .milliseconds(80)
        guard settle == nil else { return }
        settle = Task { @MainActor [weak self] in
            while let next = self?.settleAfter, next > ContinuousClock.now {
                do { try await Task.sleep(until: next, clock: .continuous) } catch { return }
            }
            guard !Task.isCancelled, let self else { return }
            self.settle = nil
            if self.pointerActive, FluxPointerState.shared.controller === self { self.hover(force: true) }
        }
    }

    @objc private func held(_ hold: UILongPressGestureRecognizer) {
        guard hold.state == .began, !FluxRemoteKeys.shared.ownsNativePress("remote.playPause") else { return }
        // Held, the key changes the mode only: its press is dropped. The
        // settings follow, and the pointer says the new mode (`announce`).
        FluxPointerState.shared.playPauseWasHeld()
        UserDefaults.standard.set(settings.mode.other.rawValue, forKey: FluxRemoteMode.storageKey)
    }

    @objc private func playPauseWatched(_ watch: UILongPressGestureRecognizer) {
        switch watch.state {
        case .began: FluxPointerState.shared.playPauseWentDown()
        case .ended: FluxPointerState.shared.playPauseWentUp()
        case .cancelled, .failed: FluxPointerState.shared.cancelPlayPause()
        default: break
        }
    }

    @objc private func idleClicked(_ click: UILongPressGestureRecognizer) {
        // Held back: the pointer rests on nothing, or on a list that glides.
        if click.state == .began { stopGlide() }
    }

    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer,
                           shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { true }

    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer, shouldReceive press: UIPress) -> Bool {
        if press.type == .playPause && FluxRemoteKeys.shared.ownsNativePress("remote.playPause") { return false }
        if press.type == .select && FluxRemoteKeys.shared.ownsNativePress("remote.select") { return false }
        return true
    }

    /// The thumb touches the surface: a list that glides stops under it.
    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        if gestureRecognizer === pan { stopGlide() }
        return true
    }

    // MARK: Drawing

    private func move(to point: CGPoint, animated: Bool) {
        position = FluxPointerMotion.clamp(point, to: view.bounds)
        hasPosition = true
        rememberPosition()
        if animated, cursor.alpha > 0, !UIAccessibility.isReduceMotionEnabled {
            UIView.animate(withDuration: 0.18, delay: 0, options: [.curveEaseOut, .beginFromCurrentState]) {
                self.cursor.place(at: self.position)
            }
        } else {
            cursor.place(at: position)
        }
        #if FLUX_CATALOG_UI_TESTING
        FluxPointerState.shared.report()
        #endif
    }

    private func show() {
        guard pointerActive else { return }
        if cursor.alpha < 1 {
            UIView.animate(withDuration: 0.15) { self.cursor.alpha = 1 }
        }
        // A run of movements extends one deadline, including every tick of a glide.
        hideAfter = ContinuousClock.now + .seconds(4)
        guard hideTask == nil else { return }
        hideTask = Task { @MainActor [weak self] in
            while let next = self?.hideAfter, next > ContinuousClock.now {
                do { try await Task.sleep(until: next, clock: .continuous) } catch { return }
            }
            guard !Task.isCancelled else { return }
            self?.hide(animated: true)
        }
    }

    private func hide(animated: Bool) {
        hideTask?.cancel()
        hideTask = nil
        guard cursor.alpha > 0 else { return }
        if animated { UIView.animate(withDuration: 0.3) { self.cursor.alpha = 0 } } else { cursor.alpha = 0 }
    }

    #if FLUX_CATALOG_UI_TESTING
    /// A bench has no thumb: it moves the pointer itself, to a point of the
    /// screen, as a thumb would, and the pointer hands the focus there.
    func benchMove(to point: CGPoint) {
        guard pointerActive else { return }
        move(to: point, animated: false)
        show()
        hover(force: true)
    }

    /// The thumb moves the pointer down a little, as far as the bottom of
    /// the page and then the page itself, unless the control `name` shows
    /// whole in the page: whether it does.
    func benchPush(toward name: String, down: Bool) -> Bool {
        guard pointerActive else { return false }
        let targets = FluxPointerTargets.shared
        guard let page = targets.page(at: position, in: layer) ?? targets.pages(in: layer).first else { return false }
        let margin = CGFloat(FluxPointerScroll.margin)
        if let target = benchTarget(name),
           down ? target.frame.maxY < page.frame.maxY - margin : target.frame.minY > page.frame.minY + margin { return true }
        if !page.frame.contains(position) {
            move(to: CGPoint(x: page.frame.midX, y: down ? page.frame.maxY - 60 : page.frame.minY + 60), animated: false)
        }
        thumbMoved(dx: 0, dy: down ? 30 : -30, velocity: 0)
        return false
    }

    private let probe = UIView()

    /// What holds the remote, as the pointer sees it: the place its screen
    /// selected, or the control of its screens that has the focus.
    func benchHeldID() -> String? {
        let list = FluxPointerTargets.shared.targets(in: layer)
        if let selected = list.first(where: { $0.holds?() == true }) { return selected.id }
        guard let item = UIFocusSystem.focusSystem(for: view)?.focusedItem, let frame = frame(of: item) else { return nil }
        return list.filter { $0.holds == nil && FluxPointerTarget.same(frame, $0.frame) }
            .min { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height }?.id
    }

    /// The control `name` of these screens, on screen: a name that ends
    /// with `*` stands for the first one, as it is read, whose name begins so.
    func benchTarget(_ name: String) -> FluxPointerTargets.Target? {
        FluxPointerTargets.shared.targets(in: layer)
            .filter { Self.benchMatches($0.id, name) && view.bounds.contains(CGPoint(x: $0.frame.midX, y: $0.frame.midY)) }
            .min { abs($0.frame.minY - $1.frame.minY) > 2 ? $0.frame.minY < $1.frame.minY : $0.frame.minX < $1.frame.minX }
    }

    static func benchMatches(_ id: String, _ name: String) -> Bool {
        name.hasSuffix("*") ? id.hasPrefix(String(name.dropLast())) : id == name
    }

    /// What the search of the controls sees, for a sweep that crosses none.
    private func diagnosis() -> String {
        func name(_ value: Any?) -> String {
            guard let value else { return "nil" }
            // A generic SwiftUI type names its parameters, commas included.
            let full = String(describing: type(of: value))
            return String(full.prefix { $0 != "<" && $0 != "," })
        }
        let root = screens.view.focusItemContainer
        let top = root.map { $0.focusItems(in: view.convert(view.bounds, to: $0.coordinateSpace)).count } ?? -1
        let all = controls(near: CGPoint(x: view.bounds.midX, y: view.bounds.midY), radius: 4000).count
        let focused = UIFocusSystem.focusSystem(for: view)?.focusedItem
        var chain: [String] = []
        var environment: (any UIFocusEnvironment)? = focused
        while let current = environment, chain.count < 10 {
            chain.append(name(current) + (current.focusItemContainer == nil ? "" : "+"))
            environment = current.parentFocusEnvironment
        }
        let mine = FluxPointerTargets.shared.targets(in: layer).count
        return "diag:targets=\(mine)/\(FluxPointerTargets.shared.count);root=\(name(root));top=\(top);all=\(all);focused=\(name(focused));env=\(chain.joined(separator: ">"))"
    }

    /// The mode and what covers the screens, as the pointer on top says;
    /// then what a sweep crossed.
    fileprivate func report() {
        let shared = FluxPointerState.shared
        let top = shared.controller ?? self
        let state = top.settings.mode == .classic ? "classic"
            : shared.suspended ? "suspended" : top.pointerActive ? "active" : "covered"
        probe.accessibilityValue = "\(state) toasts:\(shared.toasts)" + (top.rail == nil ? "" : " rail")
            + " point:" + String(format: "%.1f;%.1f", top.view.convert(top.position, to: nil).x, top.view.convert(top.position, to: nil).y)
            + (shared.trace.isEmpty ? "" : " trace:" + shared.trace.joined(separator: ","))
    }

    /// The thumb moves by `dx`, `dy`, slowly, as a bench moves it.
    func benchThumb(dx: Double, dy: Double) {
        guard pointerActive else { return }
        thumbMoved(dx: dx, dy: dy, velocity: 0)
    }

    /// "pointer-list": the pointer comes onto the list of the channels, a
    /// pointer still; the thumb down scrolls the list under it, which keeps
    /// its height and shows as the scroll pointer until the list rests, and
    /// the channel under it takes the remote; back up past the top of the
    /// list, the pointer goes on to its first row; a pull to the left takes
    /// it out of the list.
    private func sweepList(patience: Double) async {
        func rest(_ seconds: Double) async { try? await Task.sleep(nanoseconds: UInt64(seconds * patience * 1_000_000_000)) }
        let shared = FluxPointerState.shared
        let targets = FluxPointerTargets.shared
        func channel() -> FluxPointerTargets.Target? {
            targets.targets(in: layer).filter { $0.id.hasPrefix("fixture-live-") && targets.list(at: CGPoint(x: $0.frame.midX, y: $0.frame.midY), in: layer) != nil }
                .min { $0.frame.minY < $1.frame.minY }
        }
        var first: FluxPointerTargets.Target?
        for _ in 0..<Int(60 * patience) {
            first = channel()
            if first != nil { break }
            try? await Task.sleep(nanoseconds: 100_000_000)
        }
        guard let first, let list = targets.list(at: CGPoint(x: first.frame.midX, y: first.frame.midY), in: layer) else {
            shared.trace.append("miss:list")
            shared.trace.append(diagnosis())
            shared.report()
            return
        }
        // Over the list, the thumb puts the pointer on the list, which it
        // rides as a pointer.
        benchMove(to: CGPoint(x: list.list.frame.midX, y: list.list.frame.midY))
        await rest(0.3)
        benchThumb(dx: 2, dy: 0)
        shared.trace.append(rail == list.token ? "rail" : rail == nil ? "free" : "other")
        shared.trace.append(railScrolls ? "shape:scroll" : "shape:pointer")
        await rest(0.6)
        let height = position.y
        let before = shared.benchFocus ?? benchHeldID() ?? "none"
        let offset = list.list.scroll?.contentOffset.y ?? 0
        shared.trace.append("on=" + before)
        // Down the list: the list scrolls, the pointer stays at its height
        // and shows as the scroll pointer, until the list rests.
        for _ in 0..<24 { benchThumb(dx: 0, dy: 30); await rest(0.04) }
        shared.trace.append(railScrolls ? "scrolling:scroll" : "scrolling:pointer")
        await rest(0.8)
        shared.trace.append(railScrolls ? "rested:scroll" : "rested:pointer")
        let after = shared.benchFocus ?? benchHeldID() ?? "none"
        let scrolled = (list.list.scroll?.contentOffset.y ?? 0) - offset
        shared.trace.append(abs(position.y - height) < 1 ? "kept" : "moved:\(Int(position.y - height))")
        shared.trace.append(scrolled > 100 ? "scrolled" : "still:\(Int(scrolled))")
        shared.trace.append("now=" + after)
        // Back up, past the top of the list: the pointer goes on to its first
        // row, which takes the remote.
        for _ in 0..<160 where rail == list.token && position.y > list.list.frame.minY + 1 {
            benchThumb(dx: 0, dy: -15)
            await rest(0.03)
        }
        await rest(0.8)
        let held = shared.benchFocus ?? benchHeldID() ?? "none"
        let heldFrame = targets.targets(in: layer).first { $0.id == held }?.frame
        if rail != list.token {
            shared.trace.append("top:out")
        } else if let heldFrame, let topmost = channel() {
            let below = Int((heldFrame.minY - topmost.frame.minY).rounded())
            shared.trace.append(abs(below) < 4 ? "top:first-row" : "top:row+\(below)")
        } else {
            shared.trace.append("top:none")
        }
        shared.trace.append("top=" + held)
        // Across and on, past the left side: out of the list. The tiles of
        // the 0.9.18 make it as wide as the screen beside the column, which
        // the thumb crosses before it pulls past its side.
        for _ in 0..<60 where rail == list.token { benchThumb(dx: -60, dy: 0); await rest(0.05) }
        shared.trace.append(rail == list.token ? "stuck" : "out")
        await rest(0.4)
        // Back onto the list, for the click of the flow on the channel
        // there: past the margin of the frame, on to the first tile.
        for _ in 0..<30 where rail != list.token { benchThumb(dx: 30, dy: 0); await rest(0.05) }
        for _ in 0..<12 where rail == list.token && !(shared.benchFocus ?? benchHeldID() ?? "").hasPrefix("fixture-live-") {
            benchThumb(dx: 15, dy: 0)
            await rest(0.05)
        }
        await rest(0.8)
        shared.trace.append("end=" + (shared.benchFocus ?? benchHeldID() ?? "none"))
        shared.report()
    }

    /// A step of a sweep: the pointer rests on each control of `via`, then
    /// on `rests`, where it stays for the click of the flow. A step waits
    /// for its first control to show: the click of the step before opens it.
    private struct SweepStep {
        let via: [String]
        let rests: String
        /// What the flow does first, as a click where the step before
        /// rested: the step waits for it.
        var after: (() -> Bool)? = nil
    }

    /// What the pointer crosses, screen by screen, with FLUX_UI_POINTER=1.
    private static func steps(for scenario: String) -> [SweepStep] {
        switch scenario {
        // The fiche of a film, then the panel of its lists, which the click
        // on « favorite » opens.
        case "movie":
            if ProcessInfo.processInfo.environment["FLUX_UI_POINTER_TRANSITIONS"] == "1" {
                return [SweepStep(via: ["play"], rests: "favorite")]
            }
            return [SweepStep(via: ["play"], rests: "favorite"),
                    SweepStep(via: ["create"], rests: "list-0")]
        // Graphismes: a preset; a switch below the bottom of the page, which
        // the pointer pushes; the column, which shows Apparence; the key of
        // the studio there, then in the studio a screen and a theme.
        case "settings-graphics":
            // A theme other than the one kept, so that the click changes it.
            let theme = FluxDockTheme.Family.allCases.flatMap(\.themes).first { $0 != FluxDockTheme.defaultValue } ?? .defaultValue
            // The key of the studio sits under the languages, below the
            // bottom of Apparence: the pointer pushes the page down to it.
            return [SweepStep(via: ["preset-*", below + "toggle-*", "settings-page-appearance"], rests: below + "studio-dock"),
                    SweepStep(via: ["studio-scope-live"], rests: "studio-theme-" + theme.rawValue)]
        // Sources, without the dock: Home and Back at the top of the
        // column, which the pointer could not reach up to the 0.9.12 ("mode
        // pointeur impossible de cliquer sur precedent ou home", David,
        // 28/11). The click on Back leads to the home screen, whose bar
        // opens the settings again, where the click on Home leads home.
        case "settings":
            return [SweepStep(via: [DeskZone.homeID], rests: DeskZone.backID),
                    SweepStep(via: [], rests: FluxDockItem.settings.focusID),
                    SweepStep(via: [], rests: DeskZone.homeID)]
        // The settings over the picture: a row of the column, then the key
        // that closes them, at its top.
        case "player-settings":
            return [SweepStep(via: ["settings-page-network"], rests: DeskColumnHeader.closeID)]
        // The languages over the picture: an audio, then a subtitle.
        case "player-tracks":
            return [SweepStep(via: ["track-audio-a2"], rests: "track-sub-s1")]
        // The settings over the picture: the column shows Réseau, then
        // Vidéo again, and a switch of that page.
        case "player-flow":
            return [SweepStep(via: ["settings-page-network", "settings-page-video"],
                              rests: below + "toggle-Proposer de reprendre les films et les épisodes")]
        // A message over the catalogue: its OK, then a channel under it,
        // which the pointer must not reach, and its OK again.
        case "player-deep":
            return [SweepStep(via: ["desk-notice-ok", "fixture-live-58"], rests: "desk-notice-ok")]
        // Télécommande: « Souris », then « Halo », below the bottom of the
        // page, which the flow chooses; then « Classique », at its top,
        // which the mouse could not choose in 0.9.8.
        case "settings-remote":
            let halo = { UserDefaults.standard.string(forKey: FluxPointerShape.storageKey) == FluxPointerShape.halo.rawValue }
            return [SweepStep(via: ["remote-mode-pointer"], rests: below + "pointer-shape-halo"),
                    SweepStep(via: [], rests: above + "remote-mode-classic", after: halo)]
        default:
            return []
        }
    }

    /// The sweep of a bench, on the pointer on top as it goes: a panel that
    /// covers the screen brings its own.
    static func sweep(_ scenario: String) async {
        // A hosted machine answers several times more slowly; the flows say
        // how much (FLUX_UI_PATIENCE), and each rest of the pointer is as
        // much longer.
        let patience = min(10, max(1, Double(ProcessInfo.processInfo.environment["FLUX_UI_PATIENCE"] ?? "") ?? 1))
        func rest(_ seconds: Double) async { try? await Task.sleep(nanoseconds: UInt64(seconds * patience * 1_000_000_000)) }
        await rest(4)
        let shared = FluxPointerState.shared
        guard scenario != "pointer" else {
            await shared.controller?.sweepLive(patience: patience)
            return
        }
        guard scenario != "pointer-list" else {
            await shared.controller?.sweepList(patience: patience)
            return
        }
        for (number, step) in steps(for: scenario).enumerated() {
            if let after = step.after {
                let clock = ProcessInfo.processInfo
                let end = clock.systemUptime + 60 * patience
                while !after(), clock.systemUptime < end { try? await Task.sleep(nanoseconds: 100_000_000) }
            }
            for (index, name) in step.via.enumerated() {
                // The first control of a step shows once the flow has
                // clicked, or opened what holds it.
                let held = await Self.reach(name, patience: patience, waiting: index == 0 ? 60 : 6)
                shared.trace.append(held ?? "miss:" + name)
                shared.report()
            }
            let held = await Self.reach(step.rests, patience: patience, waiting: step.via.isEmpty ? 60 : 6)
            shared.trace.append((number == 0 ? "end" : "end\(number + 1)") + "=" + (held ?? "miss:" + step.rests))
            shared.report()
        }
    }

    /// Rests on the control `name`. Named `below:` + name, it lies below
    /// the bottom of its page: the pointer pushes the page down to it first;
    /// named `above:` + name, above its top, and the pointer pushes it up.
    private static func reach(_ name: String, patience: Double, waiting seconds: Double) async -> String? {
        for (mark, down) in [(below, true), (above, false)] where name.hasPrefix(mark) {
            let control = String(name.dropFirst(mark.count))
            await push(toward: control, down: down, patience: patience)
            return await rest(on: control, patience: patience, waiting: seconds)
        }
        return await rest(on: name, patience: patience, waiting: seconds)
    }

    /// A step of a sweep toward a control below the bottom of its page, or
    /// above its top.
    private static let below = "below:"
    private static let above = "above:"

    /// The pointer pushes the page until the control `name` shows.
    private static func push(toward name: String, down: Bool, patience: Double) async {
        let clock = ProcessInfo.processInfo
        let end = clock.systemUptime + 8 * patience
        while clock.systemUptime < end {
            if let top = FluxPointerState.shared.controller, top.benchPush(toward: name, down: down) { return }
            try? await Task.sleep(nanoseconds: 40_000_000)
        }
    }

    /// Moves the pointer onto the control `name` of the pointer on top, once
    /// it shows, and waits for it to hold the remote: what holds it then.
    private static func rest(on name: String, patience: Double, waiting seconds: Double) async -> String? {
        let clock = ProcessInfo.processInfo
        let shown = clock.systemUptime + seconds * patience
        var found: (controller: FluxPointerController, target: FluxPointerTargets.Target)?
        while found == nil, clock.systemUptime < shown {
            if let top = FluxPointerState.shared.controller, top.pointerActive, let target = top.benchTarget(name) {
                found = (top, target)
            } else {
                try? await Task.sleep(nanoseconds: 100_000_000)
            }
        }
        guard let controller = found?.controller, let target = found?.target else { return nil }
        // What has just opened settles first.
        try? await Task.sleep(nanoseconds: UInt64(0.4 * patience * 1_000_000_000))
        let frame = controller.benchTarget(name)?.frame ?? target.frame
        controller.benchMove(to: CGPoint(x: frame.midX, y: frame.midY))
        let held = clock.systemUptime + 3 * patience
        while clock.systemUptime < held, !(controller.benchHeldID().map { benchMatches($0, name) } ?? false) {
            try? await Task.sleep(nanoseconds: 100_000_000)
        }
        try? await Task.sleep(nanoseconds: UInt64(0.3 * patience * 1_000_000_000))
        return controller.benchHeldID()
    }

    /// "pointer": the pointer crosses the content, then the bar, as a thumb
    /// would; each control it rests on must take the focus. It ends on the
    /// first title it crossed, for the click of the flow.
    private func sweepLive(patience: Double) async {
        func rest(_ seconds: Double) async { try? await Task.sleep(nanoseconds: UInt64(seconds * patience * 1_000_000_000)) }
        let shared = FluxPointerState.shared
        let bounds = view.bounds
        let rows = [bounds.height * 0.42, bounds.height * 0.55, bounds.maxY - 150, bounds.maxY - 125, bounds.maxY - 100]
        var title: CGPoint?
        // What held the remote at launch is no control crossed: only what
        // changes from now on counts.
        var last = shared.benchFocus
        for y in rows {
            for step in 0...10 {
                let point = CGPoint(x: bounds.width * (0.2 + 0.06 * CGFloat(step)), y: y)
                benchMove(to: point)
                await rest(0.3)
                guard let id = shared.benchFocus, id != last else { continue }
                last = id
                shared.trace.append(id)
                if title == nil, id.hasPrefix("fixture-") { title = point }
            }
        }
        if !shared.trace.contains(where: { $0.hasPrefix("fixture-") }) { shared.trace.append(diagnosis()) }
        shared.trace.append("hover=asked:\(shared.asked)")
        if let title {
            benchMove(to: title)
            // Back over the title, until the focus has followed.
            for _ in 0..<Int(30 * patience) where !(shared.benchFocus ?? "").hasPrefix("fixture-") {
                try? await Task.sleep(nanoseconds: 100_000_000)
            }
            await rest(0.3)
        }
        shared.trace.append("end=" + (shared.benchFocus ?? "none"))
        shared.report()
    }
    #endif
}

/// Says at once when an arrow goes down and when it rises. A long press,
/// even of no duration, begins on the next turn of the run loop: the focus
/// engine has by then refused to move for the arrow (bench of the 0.9.5,
/// where the arrows of a flow moved nothing in the mode « Souris »). The
/// press goes on to the screens: this only watches it.
private final class FluxArrowWatch: UIGestureRecognizer {
    var changed: (_ down: Bool) -> Void = { _ in }
    var interrupted: () -> Void = {}
    private var down: Set<UIPress.PressType> = []

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent) {
        let arrows: Set<UIPress.PressType> = [.upArrow, .downArrow, .leftArrow, .rightArrow]
        var received = false
        for press in presses where arrows.contains(press.type) {
            down.insert(press.type)
            received = true
        }
        guard received else {
            down.removeAll()
            interrupted()
            state = .failed
            return
        }
        changed(true)
    }

    override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent) {
        finish(presses)
    }

    override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent) {
        finish(presses)
    }

    private func finish(_ presses: Set<UIPress>) {
        guard !down.isEmpty else { return }
        for press in presses { down.remove(press.type) }
        guard down.isEmpty else { return }
        changed(false)
        state = .failed
    }

    override func reset() {
        super.reset()
        guard !down.isEmpty else { return }
        down.removeAll()
        changed(false)
    }
}

/// Ticks of the screen for a list that glides, without the display link
/// holding the pointer.
private final class FluxDisplayLinkProxy: NSObject {
    weak var owner: FluxPointerController?
    @MainActor @objc func tick(_ link: CADisplayLink) {
        guard let owner else { link.invalidate(); return }
        owner.glided()
    }
}

/// The pointer itself, as its settings draw it, that never takes a touch.
/// Every shape has its path for its shadow, and the hand its shadow drawn
/// in its picture: Core Animation never looks for the outline of a shadow
/// while the pointer moves.
private final class FluxPointerCursor: UIView {
    private let haloLayer = CAShapeLayer()
    private let bodyLayer = CAShapeLayer()
    private let marksLayer = CAShapeLayer()
    private let pictureLayer = CALayer()
    private var drawn: String?
    /// The point that points, in the pointer's own points.
    private var hotspot = CGPoint(x: 2, y: 2)

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        accessibilityIdentifier = "flux-pointer"
        for shape in [haloLayer, bodyLayer, marksLayer] {
            shape.fillRule = .evenOdd
            shape.lineJoin = .round
            layer.addSublayer(shape)
        }
        layer.addSublayer(pictureLayer)
        pictureLayer.contentsGravity = .resize
        layer.shadowColor = UIColor.black.cgColor
        layer.shadowRadius = 6
        layer.shadowOffset = CGSize(width: 0, height: 3)
        style(shape: chosen.shape, color: chosen.color, height: chosen.height, riding: chosen.riding)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    /// On a screen at last, the pointer is drawn again at the scale of the screen.
    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil { style(shape: chosen.shape, color: chosen.color, height: chosen.height, riding: chosen.riding) }
    }

    private var chosen = (shape: FluxPointerShape.defaultValue, color: FluxPointerColor.defaultValue,
                          height: CGFloat(FluxPointerSize.defaultValue.height), riding: false)

    func style(shape: FluxPointerShape, color: FluxPointerColor, height: CGFloat, riding: Bool) {
        chosen = (shape, color, height, riding)
        let key = "\(shape.rawValue)-\(color.rawValue)-\(height)-\(riding)-\(traitCollection.displayScale)"
        guard key != drawn else { return }
        drawn = key
        let art = FluxPointerArt(shape: shape, height: height, riding: riding)
        let fill = UIColor(pointer: color)
        let edge = UIColor(pointerEdge: color)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        bounds = CGRect(origin: .zero, size: art.size)
        for sublayer in [haloLayer, bodyLayer, marksLayer, pictureLayer] as [CALayer] { sublayer.frame = bounds }
        haloLayer.path = art.halo
        haloLayer.fillColor = fill.withAlphaComponent(0.26).cgColor
        haloLayer.shadowPath = art.halo
        haloLayer.shadowColor = fill.cgColor
        haloLayer.shadowOpacity = art.halo == nil ? 0 : 0.9
        haloLayer.shadowRadius = height * 0.18
        haloLayer.shadowOffset = .zero
        bodyLayer.path = art.body
        bodyLayer.fillColor = fill.withAlphaComponent(art.bodyAlpha).cgColor
        bodyLayer.strokeColor = edge.cgColor
        bodyLayer.lineWidth = art.edge
        marksLayer.path = art.marks
        marksLayer.fillColor = edge.cgColor
        let scale = max(1, traitCollection.displayScale)
        if let symbol = art.symbol, let picture = Self.picture(of: symbol, fill: fill, edge: edge, size: art.size, scale: scale) {
            pictureLayer.contents = picture.image
            hotspot = picture.tip
            layer.shadowPath = nil
            layer.shadowOpacity = 0
        } else {
            pictureLayer.contents = nil
            hotspot = art.hotspot
            layer.shadowPath = art.body
            layer.shadowOpacity = 0.45
        }
        CATransaction.commit()
    }

    /// The point that points, on `point`.
    func place(at point: CGPoint) {
        center = CGPoint(x: point.x - hotspot.x + bounds.width / 2, y: point.y - hotspot.y + bounds.height / 2)
    }

    /// The hand, drawn once with its edge and its shadow, and the tip of
    /// its finger, found in the drawing: of its opaque points, the one
    /// furthest up and left.
    private static func picture(of symbol: String, fill: UIColor, edge: UIColor, size: CGSize,
                                scale: CGFloat) -> (image: CGImage, tip: CGPoint)? {
        let width = Int((size.width * scale).rounded(.up)), height = Int((size.height * scale).rounded(.up))
        guard width > 0, height > 0,
              let glyph = UIImage(systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: size.height * 0.7)),
              let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                      space: CGColorSpaceCreateDeviceRGB(),
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        // UIKit draws from the top.
        context.translateBy(x: 0, y: CGFloat(height))
        context.scaleBy(x: scale, y: -scale)
        UIGraphicsPushContext(context)
        defer { UIGraphicsPopContext() }
        let margin = FluxPointerArt.pictureMargin
        let fit = min((size.width - 2 * margin) / glyph.size.width, (size.height - 2 * margin) / glyph.size.height)
        let rect = CGRect(x: margin, y: margin, width: glyph.size.width * fit, height: glyph.size.height * fit)
        let line = max(1.5, size.height / 26)
        // The shadow goes down on the screen: up in the space of the bitmap.
        context.setShadow(offset: CGSize(width: 0, height: -3 * scale), blur: 6 * scale,
                          color: UIColor.black.withAlphaComponent(0.45).cgColor)
        context.beginTransparencyLayer(auxiliaryInfo: nil)
        let outline = glyph.withTintColor(edge, renderingMode: .alwaysOriginal)
        for angle in stride(from: 0.0, to: 2 * Double.pi, by: Double.pi / 4) {
            outline.draw(in: rect.offsetBy(dx: line * CGFloat(cos(angle)), dy: line * CGFloat(sin(angle))))
        }
        glyph.withTintColor(fill, renderingMode: .alwaysOriginal).draw(in: rect)
        context.endTransparencyLayer()
        guard let image = context.makeImage(), let data = context.data else { return nil }
        let bytes = data.bindMemory(to: UInt8.self, capacity: width * height * 4)
        var tip: (sum: Int, x: Int, y: Int)?
        for y in 0..<height {
            if let tip, y > tip.sum { break }
            for x in 0..<width where bytes[(y * width + x) * 4 + 3] > 170 {
                if tip == nil || x + y < tip!.sum { tip = (x + y, x, y) }
                break
            }
        }
        guard let tip else { return nil }
        return (image, CGPoint(x: CGFloat(tip.x) / scale, y: CGFloat(tip.y) / scale))
    }
}

extension UIColor {
    /// The colour of the pointer.
    convenience init(pointer color: FluxPointerColor) {
        let rgb = color.components
        self.init(red: rgb.red, green: rgb.green, blue: rgb.blue, alpha: 1)
    }

    /// The edge that sets the pointer off the picture.
    convenience init(pointerEdge color: FluxPointerColor) {
        self.init(white: color.isDark ? 1 : 0, alpha: color.isDark ? 0.9 : 0.85)
    }
}

/// What the pointer draws at a height, in its own points: its shape, what is
/// drawn over it in the colour of its edge, a light around it, and the point
/// that points. The settings draw the same (`FluxPointerGlyph`).
struct FluxPointerArt {
    /// Around the picture of the hand, for its edge and its shadow.
    static let pictureMargin: CGFloat = 9

    var size: CGSize
    var hotspot: CGPoint
    var body: CGPath
    var bodyAlpha: CGFloat = 1
    var edge: CGFloat
    var marks: CGPath?
    var halo: CGPath?
    /// A symbol drawn instead of a shape.
    var symbol: String?

    init(shape: FluxPointerShape, height: CGFloat, riding: Bool) {
        let h = max(12, height)
        edge = max(1.5, h / 22)
        if riding {
            // The scroll pointer: an upright capsule, its chevrons up and down.
            let w = (h * 0.6).rounded(), t = (h * 1.12).rounded()
            size = CGSize(width: w, height: t)
            hotspot = CGPoint(x: w / 2, y: t / 2)
            let capsule = CGRect(x: edge, y: edge, width: w - 2 * edge, height: t - 2 * edge)
            body = CGPath(roundedRect: capsule, cornerWidth: capsule.width / 2, cornerHeight: capsule.width / 2, transform: nil)
            let marks = CGMutablePath()
            let mid = w / 2, wide = w * 0.44, tall = w * 0.24
            marks.addLines(between: [CGPoint(x: mid, y: t * 0.15), CGPoint(x: mid + wide / 2, y: t * 0.15 + tall),
                                     CGPoint(x: mid - wide / 2, y: t * 0.15 + tall)])
            marks.closeSubpath()
            marks.addLines(between: [CGPoint(x: mid, y: t * 0.85), CGPoint(x: mid - wide / 2, y: t * 0.85 - tall),
                                     CGPoint(x: mid + wide / 2, y: t * 0.85 - tall)])
            marks.closeSubpath()
            let dot = w * 0.17
            marks.addEllipse(in: CGRect(x: mid - dot / 2, y: t / 2 - dot / 2, width: dot, height: dot))
            self.marks = marks
            return
        }
        switch shape {
        case .arrow:
            size = CGSize(width: (h * 0.66).rounded(.up), height: h)
            hotspot = CGPoint(x: 2, y: 2)
            let path = CGMutablePath()
            path.addLines(between: [CGPoint(x: 2, y: 2), CGPoint(x: 2, y: h * 0.80), CGPoint(x: h * 0.22, y: h * 0.62),
                                    CGPoint(x: h * 0.35, y: h * 0.94), CGPoint(x: h * 0.47, y: h * 0.89),
                                    CGPoint(x: h * 0.34, y: h * 0.58), CGPoint(x: h * 0.60, y: h * 0.58)])
            path.closeSubpath()
            body = path
        case .hand:
            let m = Self.pictureMargin
            size = CGSize(width: (h * 0.84 + 2 * m).rounded(.up), height: (h + 2 * m).rounded(.up))
            // Drawn, the tip of the finger is found in the picture; this is
            // where it stands near enough, for the settings.
            hotspot = CGPoint(x: m + h * 0.1, y: m + h * 0.04)
            body = CGMutablePath()
            symbol = "hand.point.up.left.fill"
        case .dot:
            let d = (h * 0.6).rounded()
            size = CGSize(width: d, height: d)
            hotspot = CGPoint(x: d / 2, y: d / 2)
            edge = max(1.5, d / 14)
            body = CGPath(ellipseIn: CGRect(x: edge, y: edge, width: d - 2 * edge, height: d - 2 * edge), transform: nil)
            bodyAlpha = 0.82
        case .ring:
            let d = (h * 0.72).rounded()
            size = CGSize(width: d, height: d)
            hotspot = CGPoint(x: d / 2, y: d / 2)
            let outer = d / 2 - edge, inner = outer * 0.58
            let path = CGMutablePath()
            path.addEllipse(in: CGRect(x: d / 2 - outer, y: d / 2 - outer, width: 2 * outer, height: 2 * outer))
            path.addEllipse(in: CGRect(x: d / 2 - inner, y: d / 2 - inner, width: 2 * inner, height: 2 * inner))
            body = path
        case .crosshair:
            let d = (h * 0.84).rounded()
            size = CGSize(width: d, height: d)
            hotspot = CGPoint(x: d / 2, y: d / 2)
            let c = d / 2, outer = d / 2 - edge, ring = max(3, h * 0.075), tick = max(3, h * 0.075)
            let path = CGMutablePath()
            path.addEllipse(in: CGRect(x: c - outer, y: c - outer, width: 2 * outer, height: 2 * outer))
            let inner = outer - ring
            path.addEllipse(in: CGRect(x: c - inner, y: c - inner, width: 2 * inner, height: 2 * inner))
            // Four ticks inside the ring, toward the middle, which they leave free.
            let near = outer * 0.3, far = inner - 1.5
            path.addRect(CGRect(x: c - tick / 2, y: c - far, width: tick, height: far - near))
            path.addRect(CGRect(x: c - tick / 2, y: c + near, width: tick, height: far - near))
            path.addRect(CGRect(x: c - far, y: c - tick / 2, width: far - near, height: tick))
            path.addRect(CGRect(x: c + near, y: c - tick / 2, width: far - near, height: tick))
            let dot = max(3, h * 0.08)
            path.addEllipse(in: CGRect(x: c - dot / 2, y: c - dot / 2, width: dot, height: dot))
            body = path
        case .halo:
            let d = (h * 0.95).rounded()
            size = CGSize(width: d, height: d)
            hotspot = CGPoint(x: d / 2, y: d / 2)
            let core = max(8, d * 0.24)
            body = CGPath(ellipseIn: CGRect(x: d / 2 - core / 2, y: d / 2 - core / 2, width: core, height: core), transform: nil)
            halo = CGPath(ellipseIn: CGRect(x: d * 0.1, y: d * 0.1, width: d * 0.8, height: d * 0.8), transform: nil)
        }
    }
}

/// The pointer as the settings show it, drawn as the remote will draw it.
struct FluxPointerGlyph: View {
    let shape: FluxPointerShape
    let color: FluxPointerColor
    let height: CGFloat
    var riding = false

    var body: some View {
        let art = FluxPointerArt(shape: shape, height: height, riding: riding)
        let fill = Color(uiColor: UIColor(pointer: color))
        let edge = Color(uiColor: UIColor(pointerEdge: color))
        ZStack(alignment: .topLeading) {
            if let halo = art.halo {
                Path(halo).fill(fill.opacity(0.26)).shadow(color: fill.opacity(0.9), radius: height * 0.18)
            }
            if let symbol = art.symbol {
                let m = FluxPointerArt.pictureMargin
                Image(systemName: symbol)
                    .resizable()
                    .scaledToFit()
                    .foregroundStyle(fill)
                    .shadow(color: edge, radius: 0.8)
                    .shadow(color: edge, radius: 0.8)
                    .padding(m)
            } else {
                Path(art.body).fill(fill.opacity(art.bodyAlpha), style: FillStyle(eoFill: true))
                Path(art.body).stroke(edge, style: StrokeStyle(lineWidth: art.edge, lineJoin: .round))
            }
            if let marks = art.marks {
                Path(marks).fill(edge, style: FillStyle(eoFill: true))
            }
        }
        .frame(width: art.size.width, height: art.size.height)
        .shadow(color: .black.opacity(0.45), radius: 6, y: 3)
        .accessibilityHidden(true)
    }
}

/// A word at the top of the screen when the mode changes.
private final class FluxPointerToast: UIVisualEffectView {
    private let icon = UIImageView()
    private let title = UILabel()
    private let hint = UILabel()
    private var dismiss: Task<Void, Never>?

    init() {
        super.init(effect: UIBlurEffect(style: .dark))
        isUserInteractionEnabled = false
        alpha = 0
        clipsToBounds = true
        accessibilityIdentifier = "flux-pointer-mode"
        icon.tintColor = .white
        icon.contentMode = .scaleAspectFit
        title.font = .systemFont(ofSize: 30, weight: .semibold)
        title.textColor = .white
        hint.font = .systemFont(ofSize: 21, weight: .regular)
        hint.textColor = UIColor.white.withAlphaComponent(0.7)
        let words = UIStackView(arrangedSubviews: [title, hint])
        words.axis = .vertical
        words.spacing = 2
        let row = UIStackView(arrangedSubviews: [icon, words])
        row.axis = .horizontal
        row.alignment = .center
        row.spacing = 16
        row.translatesAutoresizingMaskIntoConstraints = false
        contentView.addSubview(row)
        NSLayoutConstraint.activate([
            icon.widthAnchor.constraint(equalToConstant: 40), icon.heightAnchor.constraint(equalToConstant: 40),
            row.leadingAnchor.constraint(equalTo: contentView.leadingAnchor, constant: 28),
            row.trailingAnchor.constraint(equalTo: contentView.trailingAnchor, constant: -32),
            row.topAnchor.constraint(equalTo: contentView.topAnchor, constant: 16),
            row.bottomAnchor.constraint(equalTo: contentView.bottomAnchor, constant: -16),
        ])
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    func place(in bounds: CGRect) {
        let size = systemLayoutSizeFitting(UIView.layoutFittingCompressedSize)
        frame = CGRect(x: bounds.midX - size.width / 2, y: bounds.minY + 70, width: size.width, height: size.height)
        layer.cornerRadius = size.height / 2
    }

    func show(_ text: String, symbol: String, hint: String) {
        title.text = text
        self.hint.text = hint
        icon.image = UIImage(systemName: symbol)
        accessibilityLabel = text
        if let bounds = superview?.bounds { place(in: bounds) }
        superview?.bringSubviewToFront(self)
        UIView.animate(withDuration: 0.2) { self.alpha = 1 }
        UIAccessibility.post(notification: .announcement, argument: text)
        dismiss?.cancel()
        dismiss = Task { @MainActor [weak self] in
            #if FLUX_CATALOG_UI_TESTING
            // A remote flow on a slow machine reads it as much later.
            try? await Task.sleep(nanoseconds: UInt64(1_800_000_000 * FluxFixturePatience.factor))
            #else
            try? await Task.sleep(nanoseconds: 1_800_000_000)
            #endif
            guard !Task.isCancelled, let self else { return }
            UIView.animate(withDuration: 0.35) { self.alpha = 0 }
        }
    }
}
/// A SwiftUI button receives Select as a native press on tvOS. Observe the
/// focused button in the window, including when the pointer moved focus to it.
/// OK held down on the control that has the focus. One watch on the window
/// serves them all: each title of a catalogue brought a view and a recogniser
/// of its own, built again with every row that came on the screen.
@MainActor final class FluxSelectHolds {
    static let shared = FluxSelectHolds()

    /// What a control does as OK goes down on it, and once OK was held.
    @MainActor final class Hold {
        var began: () -> Void = {}
        var held: () -> Void = {}
    }

    private weak var current: Hold?
    private let watch: Watch

    private init() {
        watch = Watch()
        watch.allowedPressTypes = [NSNumber(value: UIPress.PressType.select.rawValue)]
        watch.allowedTouchTypes = []
        watch.cancelsTouchesInView = false
        watch.delaysTouchesBegan = false
        watch.delaysTouchesEnded = false
        watch.target = { [weak self] in self?.current }
    }

    /// The remote has come on a control, or has left it.
    func focus(_ hold: Hold, _ has: Bool) {
        if has {
            guard current !== hold else { return }
            watch.cancelPending()
            current = hold
            install()
        } else if current === hold {
            current = nil
            watch.cancelPending()
        }
    }

    private func install() {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        guard let window = scenes.compactMap(\.keyWindow).first ?? scenes.flatMap(\.windows).first, watch.view !== window else { return }
        watch.view?.removeGestureRecognizer(watch)
        window.addGestureRecognizer(watch)
    }

    /// Observe the original press without entering a recognition contest with
    /// the native SwiftUI button, which still owns release and accessibility.
    private final class Watch: UIGestureRecognizer {
        var target: (() -> Hold?)?
        private var deadline: Task<Void, Never>?
        private var started: TimeInterval?
        private static let delay = 0.65

        override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent) {
            guard !FluxRemoteKeys.shared.ownsNativePress("remote.select"),
                  presses.contains(where: { $0.type == .select }), let hold = target?() else { state = .failed; return }
            cancelPending()
            started = event.timestamp
            let until = ContinuousClock.now + .seconds(Self.delay)
            deadline = Task { @MainActor [weak self, weak hold] in
                try? await Task.sleep(until: until, clock: .continuous)
                guard !Task.isCancelled, let self, let hold, target?() === hold else { return }
                started = nil
                deadline = nil
                hold.held()
            }
            hold.began()
        }
        override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent) {
            // The release can reach the main actor before a delayed timer.
            let held = started.map { event.timestamp - $0 >= Self.delay } ?? false
            cancelPending()
            if held { target?()?.held() }
            state = .failed
        }
        override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent) { cancelPending(); state = .failed }
        func cancelPending() { deadline?.cancel(); deadline = nil; started = nil }
        override func reset() { cancelPending(); super.reset() }
        override func canPrevent(_ preventedGestureRecognizer: UIGestureRecognizer) -> Bool { false }
        override func canBePrevented(by preventingGestureRecognizer: UIGestureRecognizer) -> Bool { false }
    }
}

/// In the label of a button: what OK held down on it does.
struct FluxSelectHold: ViewModifier {
    let began: () -> Void
    let held: () -> Void
    @Environment(\.isFocused) private var focused
    @State private var hold = FluxSelectHolds.Hold()

    func body(content: Content) -> some View {
        hold.began = began
        hold.held = held
        return content
            .onChange(of: focused, initial: true) { _, now in FluxSelectHolds.shared.focus(hold, now) }
            .onDisappear { FluxSelectHolds.shared.focus(hold, false) }
    }
}


#endif

#if !os(tvOS)
extension View {
    /// Only a television has a pointer that scrolls a list (`fluxPointerList`).
    func fluxPointerList(horizontal: Bool = false) -> some View { self }
}

#endif
