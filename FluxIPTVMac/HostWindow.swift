#if os(macOS)
import AppKit
import SwiftUI

/// The window that holds the screens, for what is its own: its full screen
/// and its closing. A window that is changing to or from full screen ignores
/// the next order; that order is kept here, and given once the change is over.
@MainActor final class FluxHostWindow {
    fileprivate(set) weak var window: NSWindow?
    private var change: (entering: Bool, since: Date)?
    private var wanted: Bool?

    func holds(_ notice: Notification) -> Bool {
        guard let window else { return false }
        return notice.object as? NSWindow === window
    }
    /// In full screen once the changes under way are over.
    var isFullScreen: Bool { wanted ?? underWay?.entering ?? window?.styleMask.contains(.fullScreen) ?? false }
    /// A change that failed says nothing of it: it does not hold the others.
    private var underWay: (entering: Bool, since: Date)? {
        change.flatMap { Date().timeIntervalSince($0.since) < 4 ? $0 : nil }
    }

    func setFullScreen(_ shown: Bool) {
        guard let window, shown != isFullScreen else { return }
        if let underWay { wanted = shown == underWay.entering ? nil : shown }
        else { wanted = nil; window.toggleFullScreen(nil) }
    }
    func changing(entering: Bool) { change = (entering, Date()) }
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
