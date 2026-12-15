import SwiftUI
import Combine
#if os(macOS)
import AppKit
#else
import UIKit
import UIKit.UIGestureRecognizerSubclass
#endif

/// One app-local router; no event tap, accessibility permission or global key
/// logging. The settings sheet learns from the same adapter as normal playback.
@MainActor final class FluxRemoteKeys: ObservableObject {
    static let shared = FluxRemoteKeys()
    static var platform: RemoteKeyPlatform {
        #if os(tvOS)
        .tvOS
        #else
        .macOS
        #endif
    }
    @Published private(set) var preferences: RemoteKeyPreferences
    @Published private(set) var capture = RemoteKeyCapture()
    @Published private(set) var conflict: RemoteKeyAction?
    @Published private(set) var notice = ""
    @Published var configuring = false
    var suspended = false {
        didSet {
            #if os(macOS)
            // A held key that opens a sheet rises in the window of the sheet:
            // still down here, it took the next press of the same key.
            if suspended, !oldValue { releaseAll() }
            #endif
        }
    }
    var action: ((RemoteKeyAction, RemoteKeyPhase) -> Bool)?
    var heldConsumed: ((RemoteKeyStroke) -> Void)?
    fileprivate private(set) weak var owner: AnyObject?

    fileprivate func attach(_ target: AnyObject) {
        guard owner !== target else { return }
        releaseAll()
        recentConsumed = nil
        recentMove = nil
        owner = target
    }

    fileprivate func detach(_ target: AnyObject) {
        guard owner === target else { return }
        releaseAll()
        action = nil
        heldConsumed = nil
        owner = nil
    }

    private var timeout: Task<Void, Never>?
    private let defaults: UserDefaults
    private static let selectHoldDelay = 0.65
    private static let directionHoldDelay = 0.6
    private static let repeatDelay = 0.3
    private struct Press {
        let action: RemoteKeyAction
        let native: Bool
        let timestamp: TimeInterval?
        var consumed: Bool
        var held = false
        var repeatDelivered = false
        var holdChecked = false
        var timer: Task<Void, Never>?
        var repeating: Task<Void, Never>?
    }
    private var down: [RemoteKeyStroke: Press] = [:]
    private var captureDown: Set<RemoteKeyStroke> = []
    private var recentConsumed: (stroke: RemoteKeyStroke, at: TimeInterval)?
    private var recentMove: (stroke: RemoteKeyStroke, at: TimeInterval)?

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        #if os(tvOS)
        preferences = .load(from: defaults, fallback: .appleClickpad)
        #else
        preferences = .load(from: defaults, fallback: .keyboard)
        #endif
    }
    var activeProfile: RemoteKeyProfile {
        get { preferences.activeProfile }
        set { cancelCapture(); releaseAll(); preferences.activeProfile = newValue; persist() }
    }
    var captureVisible: Bool { capture.waiting || capture.detected != nil || conflict != nil }
    var availableActions: [RemoteKeyAction] { RemoteKeyAction.available(on: Self.platform) }
    func key(for action: RemoteKeyAction) -> RemoteKeyStroke? { preferences.bindings()[action] }
    func reset() { cancelCapture(); releaseAll(); preferences.resetActiveProfile(); persist(); notice = "Profil réinitialisé." }
    private func persist() {
        do { try preferences.save(to: defaults) }
        catch { notice = "Impossible d’enregistrer les touches." }
    }
    func learn(_ action: RemoteKeyAction?) {
        releaseAll(); conflict = nil; notice = ""
        capture.begin(action, at: ProcessInfo.processInfo.systemUptime)
        timeout?.cancel()
        timeout = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 12_000_000_000)
            guard !Task.isCancelled, let self else { return }
            if capture.expire(at: ProcessInfo.processInfo.systemUptime) { notice = "Aucune touche reçue. Réessayez avec une touche transmise par cet appareil." }
        }
    }
    func cancelCapture() { timeout?.cancel(); timeout = nil; capture.cancel(); conflict = nil }
    func confirm(swapping: Bool) {
        guard let stroke = capture.detected, let target = capture.action else { return }
        if preferences.assign(stroke, to: target, on: Self.platform, replacingConflict: !swapping, swappingConflict: swapping) == .assigned {
            persist(); cancelCapture(); notice = "Affectation enregistrée."
        }
    }
    private func captureKey(_ stroke: RemoteKeyStroke) {
        if stroke.isCancellation { cancelCapture(); return }
        if stroke.isReserved { notice = "Cette combinaison reste réservée au système."; return }
        let target = capture.action
        guard capture.receive(stroke, at: ProcessInfo.processInfo.systemUptime) else { return }
        timeout?.cancel()
        guard let target else { notice = "Touche détectée."; return }
        switch preferences.assign(stroke, to: target, on: Self.platform) {
        case .assigned: persist(); cancelCapture(); notice = "Affectation enregistrée."
        case .conflict(let other): conflict = other
        case .reserved: notice = "Cette combinaison reste réservée au système."
        case .unavailable: notice = "Cette action n’est pas disponible sur cet appareil."
        }
    }
    /// True means this single physical event belongs to the mapper. Original
    /// arrows are observed, and passed through until an explicit long hold wins.
    @discardableResult func began(_ stroke: RemoteKeyStroke, repeating: Bool = false, editingText: Bool = false,
                                  timestamp: TimeInterval? = nil,
                                  responderDirection: ((RemoteKeyAction) -> Bool)? = nil) -> Bool {
        if capture.waiting {
            if stroke.isReserved { notice = "Cette combinaison reste réservée au système."; return false }
            captureDown.insert(stroke)
            if !repeating { captureKey(stroke) }
            return true
        }
        if captureDown.contains(stroke) { return true }
        if let press = down[stroke] {
            if !press.native && press.action.isDirection && !press.held {
                down[stroke]?.repeatDelivered = true
                _ = action?(press.action, .repeatPress)
            }
            return press.consumed
        }
        guard !repeating, !configuring, !editingText else { return false }
        let resolution = preferences.resolution(for: stroke, on: Self.platform, editingText: editingText)
        #if os(macOS)
        // The panel that is replacing its responder can claim the original
        // arrow. Leave repeats and key-up to the newly focused control.
        if resolution == .native, let intent = stroke.nativeAction, intent.isDirection,
           responderDirection?(intent) == true { return true }
        #endif
        guard !suspended else { return false }
        switch resolution {
        case .suppressed: captureDown.insert(stroke); return true
        case .native:
            guard let intent = stroke.nativeAction, intent.isDirection else { return false }
            let consumed = action?(intent, .nativePress) ?? false
            install(stroke, intent: intent, native: true, consumed: consumed, timestamp: timestamp)
            return consumed
        case .action(let intent):
            // Start the hold and repeat clocks at key-down. Moving a large
            // catalogue can synchronously lay out its destination.
            install(stroke, intent: intent, native: false, consumed: true, timestamp: timestamp)
            if intent != .select { _ = action?(intent, .press) }
            return true
        }
    }
    private func install(_ stroke: RemoteKeyStroke, intent: RemoteKeyAction, native: Bool, consumed: Bool,
                         timestamp: TimeInterval?) {
        let began = ContinuousClock.now
        var press = Press(action: intent, native: native, timestamp: timestamp, consumed: consumed)
        if intent.isDirection || intent == .select {
            let holdDeadline = began + .seconds(intent == .select ? Self.selectHoldDelay : Self.directionHoldDelay)
            press.timer = Task { @MainActor [weak self] in
                try? await Task.sleep(until: holdDeadline, clock: .continuous)
                guard !Task.isCancelled, let self, var current = down[stroke] else { return }
                current.holdChecked = true
                down[stroke] = current
                let handled = action?(intent, .hold) ?? false
                // Opening a sheet can synchronously release every key.
                guard !Task.isCancelled, down[stroke] != nil else { return }
                if handled || intent == .select {
                    current.held = true; current.consumed = true; down[stroke] = current
                    heldConsumed?(stroke)
                }
            }
        }
        if !native && intent.isDirection && stroke.code.hasPrefix("remote.") {
            press.repeating = Task { @MainActor [weak self] in
                try? await Task.sleep(until: began + .seconds(Self.repeatDelay), clock: .continuous)
                while !Task.isCancelled {
                    guard let self, let current = down[stroke], !current.held else { return }
                    down[stroke]?.repeatDelivered = true
                    _ = action?(intent, .repeatPress)
                    try? await Task.sleep(nanoseconds: 150_000_000)
                }
            }
        }
        down[stroke] = press
    }
    @discardableResult func ended(_ stroke: RemoteKeyStroke, cancelled: Bool = false, timestamp: TimeInterval? = nil) -> Bool {
        if captureDown.remove(stroke) != nil {
            recentConsumed = (stroke, ProcessInfo.processInfo.systemUptime); return true
        }
        guard let press = down.removeValue(forKey: stroke) else { return false }
        press.timer?.cancel(); press.repeating?.cancel()
        // A slow layout can leave both timers queued behind the release event.
        // Only the remote has a repeat clock here. AppKit owns keyboard repeat.
        if !cancelled, !press.native, press.action.isDirection, !press.held, stroke.code.hasPrefix("remote."),
           let start = press.timestamp, let end = timestamp {
            let elapsed = end - start
            let handledHold = !press.holdChecked && elapsed >= Self.directionHoldDelay && action?(press.action, .hold) == true
            if !handledHold, !press.repeatDelivered, elapsed >= Self.repeatDelay {
                _ = action?(press.action, .repeatPress)
            }
        }
        if !cancelled, !press.native, press.action == .select, !press.held {
            if let start = press.timestamp, let end = timestamp, end - start >= Self.selectHoldDelay {
                _ = action?(.select, .hold)
            } else {
                _ = action?(.select, .press)
            }
        }
        if press.consumed { recentConsumed = (stroke, ProcessInfo.processInfo.systemUptime) }
        return press.consumed
    }
    private func justConsumed(_ stroke: RemoteKeyStroke) -> Bool {
        guard let receipt = recentConsumed else { return false }
        return receipt.stroke == stroke && ProcessInfo.processInfo.systemUptime - receipt.at < 0.15
    }
    func observes(_ stroke: RemoteKeyStroke) -> Bool { down[stroke] != nil }
    /// An arrow is down, whatever it does: the edges of a screen wait for its
    /// release (`DeskEdges`).
    var holdsDirection: Bool { down.values.contains { $0.action.isDirection } }
    func consumes(_ stroke: RemoteKeyStroke) -> Bool { captureDown.contains(stroke) || down[stroke]?.consumed == true }
    func releaseAll() { for press in down.values { press.timer?.cancel(); press.repeating?.cancel() }; down.removeAll(); captureDown.removeAll() }
    func ownsNativePress(_ code: String) -> Bool {
        let stroke = RemoteKeyStroke(code)
        if capture.waiting || captureDown.contains(stroke) || justConsumed(stroke) { return true }
        guard !configuring && !suspended else { return false }
        switch preferences.resolution(for: stroke, on: Self.platform) {
        case .native: return false
        case .suppressed, .action: return true
        }
    }
    /// iPad hardware keys enter here before ContentView's legacy keyboard
    /// cases. Mac events have already passed the app-local NSEvent monitor.
    @discardableResult func receive(_ press: KeyPress) -> Bool {
        let shift = press.modifiers.contains(.shift)
        func stroke(shift: Bool) -> RemoteKeyStroke {
            .keyboard(character: String(press.key.character), shift: shift,
                      systemModifier: !press.modifiers.intersection([.command, .control, .option]).isEmpty)
        }
        // Shift may rise before its key.
        if press.phase == .up { return ended(stroke(shift: shift)) || ended(stroke(shift: !shift)) }
        let stroke = stroke(shift: shift)
        return began(stroke, repeating: press.phase == .repeat)
    }
    #if os(tvOS)
    /// Swipes on the tactile Siri Remote arrive as move commands instead
    /// of button presses. They share the same learned direction identities.
    var directionMappingActive: Bool {
        ["up", "down", "left", "right"].contains {
            preferences.resolution(for: .init("remote." + $0), on: Self.platform) != .native
        }
    }
    /// `judged`: the slide that says it has been found long enough (`ZapSlide`).
    @discardableResult func receiveMove(_ direction: MoveCommandDirection, judged: Bool = false) -> Bool {
        if !judged, FluxPointerState.shared.judgesSlide(direction) { return true }
        let intent: RemoteKeyAction
        switch direction {
        case .up: intent = .up
        case .down: intent = .down
        case .left: intent = .left
        case .right: intent = .right
        default: return false
        }
        let stroke = RemoteKeyStroke("remote." + intent.rawValue)
        if capture.waiting { captureKey(stroke); return true }
        if observes(stroke) || captureDown.contains(stroke) { return consumes(stroke) }
        if justConsumed(stroke) { return true }
        guard !configuring, !suspended else { return false }
        switch preferences.resolution(for: stroke, on: Self.platform) {
        case .native: return false
        case .suppressed: return true
        case .action(let mapped):
            let now = ProcessInfo.processInfo.systemUptime
            // The same SwiftUI move can bubble from a specialised control
            // to the catalogue fallback in the same event turn.
            if let recentMove, recentMove.stroke == stroke, now - recentMove.at < 0.03 { return true }
            recentMove = (stroke, now)
            _ = action?(mapped, .press)
            return true
        }
    }
    #endif
}

extension View {
    /// Attach once to the catalogue. Only changes/new shortcuts are consumed;
    /// text entry, system shortcuts and unchanged native gestures keep ownership.
    func fluxRemoteKeyInput(suspended: Bool, action: @escaping (RemoteKeyAction, RemoteKeyPhase) -> Bool) -> some View {
        background(FluxRemoteKeyAdapter(suspended: suspended, action: action).frame(width: 0, height: 0))
            #if os(tvOS)
            .onKeyPress(phases: [.down, .repeat, .up]) { press in
                FluxRemoteKeys.shared.receive(press) ? .handled : .ignored
            }
            .onMoveCommand(perform: FluxRemoteKeys.shared.directionMappingActive ? { direction in
                _ = FluxRemoteKeys.shared.receiveMove(direction)
            } : nil)
            #endif
            #if os(macOS)
            .onReceive(NotificationCenter.default.publisher(for: NSApplication.didResignActiveNotification)) { _ in
                FluxRemoteKeys.shared.releaseAll()
            }
            #else
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.willResignActiveNotification)) { _ in
                FluxRemoteKeys.shared.releaseAll()
            }
            #endif
    }
}

#if os(macOS)
#if FLUX_CATALOG_UI_TESTING
extension FluxRemoteKeys {
    /// An inactive fixture window cannot receive NSApplication's local monitors.
    /// Dispatch through its own installed target before its responder chain.
    static func routeBackgroundFixtureKey(_ event: NSEvent, in window: NSWindow) -> Bool {
        func target(in view: NSView) -> FluxRemoteKeyAdapter.Target? {
            if let target = view as? FluxRemoteKeyAdapter.Target { return target }
            return view.subviews.lazy.compactMap(target(in:)).first
        }
        return window.contentView.flatMap(target(in:))?.routeKeyboardEvent(event) ?? false
    }
}
#endif
private struct FluxRemoteKeyAdapter: NSViewRepresentable {
    let suspended: Bool
    let action: (RemoteKeyAction, RemoteKeyPhase) -> Bool
    final class Target: NSView {
        var monitor: Any?
        private var pressedKeys: [UInt16: RemoteKeyStroke] = [:]
        var windowAction: ((RemoteKeyAction, RemoteKeyPhase) -> Bool)?
        var windowSuspended = false
        /// The router is one for the application: the keys of a window act on
        /// that window, whichever of two was drawn last.
        func takeRouter() {
            let router = FluxRemoteKeys.shared
            router.attach(self)
            if router.suspended != windowSuspended { router.suspended = windowSuspended }
            router.action = windowAction
        }
        func routeKeyboardEvent(_ event: NSEvent) -> Bool {
            guard let window else { return false }
            takeRouter()
            let router = FluxRemoteKeys.shared
            let stroke = RemoteKeyStroke.keyboard(character: event.charactersIgnoringModifiers ?? "",
                shift: event.modifierFlags.contains(.shift),
                systemModifier: !event.modifierFlags.intersection([.command, .control, .option]).isEmpty)
            if event.type == .keyUp {
                return router.ended(pressedKeys.removeValue(forKey: event.keyCode) ?? stroke, timestamp: event.timestamp)
            }
            if !event.isARepeat { pressedKeys[event.keyCode] = stroke }
            return router.began(pressedKeys[event.keyCode] ?? stroke, repeating: event.isARepeat,
                                editingText: window.firstResponder is NSText, timestamp: event.timestamp,
                                responderDirection: { self.windowAction?($0, .responderTransition) ?? false })
        }
        @objc private func resigned(_ notification: Notification) {
            pressedKeys.removeAll()
            FluxRemoteKeys.shared.detach(self)
        }
        func detach() {
            NotificationCenter.default.removeObserver(self, name: NSWindow.didResignKeyNotification, object: nil)
            if let monitor { NSEvent.removeMonitor(monitor); self.monitor = nil }
            pressedKeys.removeAll()
            FluxRemoteKeys.shared.detach(self)
        }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            detach()
            guard let host = window else { return }
            NotificationCenter.default.addObserver(self, selector: #selector(resigned(_:)),
                                                   name: NSWindow.didResignKeyNotification, object: host)
            if host.isKeyWindow { takeRouter() }
            monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .keyUp, .systemDefined]) { [weak self] event in
                guard let self, let window, window.isKeyWindow, NSApp.isActive,
                      event.window === window || (event.type == .systemDefined && NSApp.keyWindow === window) else { return event }
                let router = FluxRemoteKeys.shared
                // NX auxiliary consumer keys delivered to this application.
                // Power, volume, brightness and unrecognised system events
                // deliberately stay with macOS. This is not a global event tap.
                if event.type == .systemDefined {
                    guard let media = RemoteMediaKeyEvent(subtype: Int(event.subtype.rawValue), data: event.data1) else { return event }
                    takeRouter()
                    let consumed = media.isDown ? router.began(media.stroke, repeating: media.isRepeat,
                                                               editingText: window.firstResponder is NSText, timestamp: event.timestamp)
                                                : router.ended(media.stroke, timestamp: event.timestamp)
                    return consumed ? nil : event
                }
                let consumed = routeKeyboardEvent(event)
                return consumed ? nil : event
            }
        }
    }
    func makeNSView(context: Context) -> Target { Target() }
    func updateNSView(_ view: Target, context: Context) {
        view.windowAction = action; view.windowSuspended = suspended
        if view.window?.isKeyWindow == true { view.takeRouter() }
    }
    static func dismantleNSView(_ view: Target, coordinator: ()) {
        view.detach()
        view.windowAction = nil
    }
}
#elseif os(tvOS)
private struct FluxRemoteKeyAdapter: UIViewRepresentable {
    let suspended: Bool
    let action: (RemoteKeyAction, RemoteKeyPhase) -> Bool
    final class Target: UIView {
        let watch = Watch()
        override func didMoveToWindow() {
            super.didMoveToWindow()
            if watch.view !== window { watch.view?.removeGestureRecognizer(watch) }
            if watch.view == nil { window?.addGestureRecognizer(watch) }
        }
    }
    /// Capture only presses delivered by UIKit. Keyboard text is handled by
    /// SwiftUI on iOS; no undocumented HID callback or synthetic event is used.
    final class Watch: UIGestureRecognizer {
        private var strokes: Set<RemoteKeyStroke> = []
        private var owning = false
        func consumeHeld(_ stroke: RemoteKeyStroke) {
            guard strokes.contains(stroke) else { return }
            owning = true
            if state == .possible { state = .began }
        }
        override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent) {
            let router = FluxRemoteKeys.shared
            guard router.owner === self else { state = .failed; return }
            for press in presses {
                guard press.key == nil, let stroke = Self.stroke(press.type) else { continue }
                let typing = view?.window?.flatFirstResponder is any UIKeyInput
                let consumed = router.began(stroke, editingText: typing, timestamp: event.timestamp)
                if consumed || router.observes(stroke) { strokes.insert(stroke) }
                owning = owning || consumed
            }
            if owning && state == .possible { state = .began }
            else if strokes.isEmpty && state == .possible { state = .failed }
        }
        override func pressesChanged(_ presses: Set<UIPress>, with event: UIPressesEvent) {
            for stroke in strokes where FluxRemoteKeys.shared.consumes(stroke) { owning = true }
            if owning && state == .possible { state = .began }
        }
        override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent) { finish(presses, cancelled: false, timestamp: event.timestamp) }
        override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent) { finish(presses, cancelled: true, timestamp: event.timestamp) }
        private func finish(_ presses: Set<UIPress>, cancelled: Bool, timestamp: TimeInterval) {
            guard FluxRemoteKeys.shared.owner === self else { return }
            // A second button can rise while the first is still held.
            for press in presses {
                guard press.key == nil, let stroke = Self.stroke(press.type), strokes.remove(stroke) != nil else { continue }
                owning = FluxRemoteKeys.shared.ended(stroke, cancelled: cancelled, timestamp: timestamp) || owning
            }
            guard strokes.isEmpty, state == .possible || state == .began || state == .changed else { return }
            state = owning ? (cancelled ? .cancelled : .ended) : .failed
        }
        override func reset() {
            if FluxRemoteKeys.shared.owner === self {
                for stroke in strokes { _ = FluxRemoteKeys.shared.ended(stroke, cancelled: true) }
            }
            strokes.removeAll(); owning = false; super.reset()
        }
        override func canPrevent(_ preventedGestureRecognizer: UIGestureRecognizer) -> Bool { owning }
        override func canBePrevented(by preventingGestureRecognizer: UIGestureRecognizer) -> Bool { false }
        static func stroke(_ type: UIPress.PressType) -> RemoteKeyStroke? {
            if #available(tvOS 18.1, *) {
                if type == .tvRemoteFourColors { return .init("remote.colors") }
                if type == .tvRemoteOneTwoThree { return .init("remote.numbers") }
            }
            return switch type {
            case .upArrow: .init("remote.up")
            case .downArrow: .init("remote.down")
            case .leftArrow: .init("remote.left")
            case .rightArrow: .init("remote.right")
            case .select: .init("remote.select")
            case .menu: .init("remote.menu")
            case .playPause: .init("remote.playPause")
            case .pageUp: .init("remote.pageUp")
            case .pageDown: .init("remote.pageDown")
            default: nil
            }
        }
    }
    func makeUIView(context: Context) -> Target {
        let view = Target()
        view.isUserInteractionEnabled = false; view.accessibilityElementsHidden = true
        view.watch.allowedPressTypes = [UIPress.PressType.upArrow, .downArrow, .leftArrow, .rightArrow,
                                        .select, .menu, .playPause, .pageUp, .pageDown].map { NSNumber(value: $0.rawValue) }
        if #available(tvOS 18.1, *) {
            view.watch.allowedPressTypes += [UIPress.PressType.tvRemoteFourColors, .tvRemoteOneTwoThree].map { NSNumber(value: $0.rawValue) }
        }
        view.watch.allowedTouchTypes = []
        view.watch.cancelsTouchesInView = true
        view.watch.delaysTouchesBegan = false; view.watch.delaysTouchesEnded = false
        return view
    }
    func updateUIView(_ view: Target, context: Context) {
        let router = FluxRemoteKeys.shared
        if router.owner !== view.watch {
            router.attach(view.watch)
            router.heldConsumed = { [weak watch = view.watch] stroke in watch?.consumeHeld(stroke) }
        }
        router.suspended = suspended
        router.action = action
    }
    static func dismantleUIView(_ view: Target, coordinator: ()) {
        FluxRemoteKeys.shared.detach(view.watch)
        view.watch.view?.removeGestureRecognizer(view.watch)
    }
}
private extension UIView {
    var flatFirstResponder: UIView? {
        if isFirstResponder { return self }
        return subviews.lazy.compactMap { $0.flatFirstResponder }.first
    }
}
#else
private struct FluxRemoteKeyAdapter: UIViewRepresentable {
    let suspended: Bool
    let action: (RemoteKeyAction, RemoteKeyPhase) -> Bool
    func makeUIView(context: Context) -> UIView { UIView() }
    func updateUIView(_ view: UIView, context: Context) {
        FluxRemoteKeys.shared.suspended = suspended; FluxRemoteKeys.shared.action = action
    }
    static func dismantleUIView(_ view: UIView, coordinator: ()) { FluxRemoteKeys.shared.releaseAll() }
}
#endif
