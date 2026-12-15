#if os(macOS)
import AppKit
import Combine
import SwiftUI

/// The window that holds the screens, for what is its own: its full screen
/// and its closing. A window that is changing to or from full screen ignores
/// the next order; that order is kept here, and given once the change is over.
@MainActor final class FluxHostWindow {
    fileprivate(set) weak var window: NSWindow? {
        didSet {
            if oldValue !== window { change = nil; wanted = nil }
        }
    }
    private var change: (entering: Bool, since: ContinuousClock.Instant)?
    private var wanted: Bool?

    // WindowGroup shares one player. Transfer it before the old window
    // leaves full screen, so closing that window cannot stop the new film.
    private static let owners = NSMapTable<AnyObject, FluxHostWindow>(
        keyOptions: [.weakMemory, .objectPointerPersonality], valueOptions: .weakMemory)
    let playbackTransferred = PassthroughSubject<Void, Never>()

    func claimPlayback(_ player: AnyObject) {
        let previous = Self.owners.object(forKey: player)
        guard previous !== self else { return }
        Self.owners.setObject(self, forKey: player)
        previous?.playbackTransferred.send(())
    }

    func releasePlayback(_ player: AnyObject) -> Bool {
        guard Self.owners.object(forKey: player) === self else { return false }
        Self.owners.removeObject(forKey: player)
        return true
    }

    func holds(_ notice: Notification) -> Bool {
        guard let window else { return false }
        return notice.object as? NSWindow === window
    }
    /// In full screen once the changes under way are over.
    var isFullScreen: Bool {
        if let underWay { return wanted ?? underWay.entering }
        return window?.styleMask.contains(.fullScreen) ?? false
    }
    /// A change that failed says nothing of it: it does not hold the others.
    private var underWay: (entering: Bool, since: ContinuousClock.Instant)? {
        change.flatMap { ContinuousClock.now < $0.since + .seconds(4) ? $0 : nil }
    }

    func setFullScreen(_ shown: Bool) {
        guard let window, shown != isFullScreen else { return }
        if let underWay { wanted = shown == underWay.entering ? nil : shown }
        else { wanted = nil; window.toggleFullScreen(nil) }
    }
    func changing(entering: Bool) {
        if underWay == nil { wanted = nil }
        change = (entering, .now)
    }
    /// The window is in full screen, or back in its place.
    func changed(entered: Bool) {
        change = nil
        guard let next = wanted else { return }
        wanted = nil
        if next != entered { window?.toggleFullScreen(nil) }
    }
}

/// Tells `host` which window the view stands in. It draws nothing, and the
/// pointer goes through it.
struct FluxHostWindowReader: NSViewRepresentable {
    let host: FluxHostWindow
    final class Probe: NSView {
        var host: FluxHostWindow?
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let window { host?.window = window }
        }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
    }
    func makeNSView(context: Context) -> Probe {
        let view = Probe()
        view.host = host
        view.setAccessibilityElement(false)
        return view
    }
    func updateNSView(_ view: Probe, context: Context) {}
}
#endif
