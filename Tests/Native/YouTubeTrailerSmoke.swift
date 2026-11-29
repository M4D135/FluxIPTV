#if os(macOS) && FLUX_YOUTUBE_TRAILER_TESTING
import AppKit
import Foundation
import WebKit

private enum TrailerWebSmokeFailure: Error, CustomStringConvertible {
    case assertion(String)
    var description: String { switch self { case .assertion(let message): return message } }
}

/// Exercises the production WKWebView bridge with a local IFrame API stub.
/// This proves lifecycle and event handling, not YouTube network playback.
@main private struct YouTubeTrailerSmoke {
    @MainActor static func main() {
        let application = NSApplication.shared
        application.setActivationPolicy(.accessory)
        Task { @MainActor in
            do {
                try await run()
                print("PASS: official-player bridge ready/playing distinction, autoplay, pause, replay, blocked/error events, stable updates, stale-event rejection and teardown.")
                print("Local IFrame API fixture only; no live YouTube video or service availability was tested.")
                exit(0)
            } catch { fputs("FAIL: \(error)\n", stderr); exit(1) }
        }
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 60_000_000_000)
            fputs("FAIL: YouTube bridge smoke exceeded its 60-second deadline.\n", stderr); exit(1)
        }
        application.run()
    }

    @MainActor private static func run() async throws {
        let first = YouTubeTrailer(videoID: "abcdefghijk")!
        let second = YouTubeTrailer(videoID: "lmnopqrstuv")!
        var events: [TrailerWebEvent] = []
        let record: (TrailerWebEvent) -> Void = { events.append($0) }
        let coordinator = YouTubeTrailerCoordinator()
        coordinator.testingScriptURL = URL(string: "data:application/javascript;base64," + Data(fakeAPI.utf8).base64EncodedString())!
        let view = coordinator.makeWebView(trailer: first, command: nil, event: record)
        let window = NSWindow(contentRect: NSRect(x: -2400, y: 100, width: 960, height: 540),
                              styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = view
        window.orderFrontRegardless()
        defer { coordinator.stop(); window.orderOut(nil) }
        try await eventuallyJS("The local API did not load.", in: view, "!!window.fluxFake")
        try require(events.isEmpty, "Loading a page must not announce playback before the API reports it.")
        try require(coordinator.pageLoads == 1, "The initial view loaded more than one document.")
        let origin = try await view.evaluateJavaScript("window.fluxFake.options.playerVars.origin") as? String
        try require(origin == YouTubeTrailerCoordinator.appOrigin.absoluteString, "The player lost the registered app origin.")
        try await eventuallyJS("The page did not keep the official controls and referrer policy.", in: view,
                              "window.fluxFake.options.playerVars.controls === 1 && document.querySelector('meta[name=referrer]').content === 'strict-origin-when-cross-origin'")

        try await commandJS("window.fluxFake.ready();", phase: "initial ready", in: view)
        try await eventually("The visible player did not autoplay once ready.") { events.contains(.playing) }
        try require(events.first == .ready, "The bridge conflated ready with playing.")
        let pause = TrailerWebCommand(action: .pause)
        coordinator.update(trailer: first, command: pause, event: record)
        try await eventually("The pause command never reached the IFrame.") { events.last == .paused }
        coordinator.update(trailer: first, command: pause, event: record)
        coordinator.update(trailer: first, command: pause, event: record)
        try await eventuallyJS("One command was replayed by unrelated view updates.", in: view,
                              "window.fluxFake.pauses === 1 && window.fluxFake.plays === 1")
        try require(coordinator.pageLoads == 1, "Updating SwiftUI reloaded the playing document.")
        coordinator.update(trailer: first, command: TrailerWebCommand(action: .play), event: record)
        try await eventually("The replay command did not resume.") { events.last == .playing }
        try await commandJS("window.fluxFake.state(3);", phase: "buffering", in: view)
        try await eventually("Buffering was not reported.") { events.last == .buffering }
        try await commandJS("window.fluxFake.block();", phase: "autoplay refusal", in: view)
        try await eventually("Autoplay refusal was not reported.") { events.last == .blocked }
        try await commandJS("window.fluxFake.error(100);", phase: "unavailable video", in: view)
        try await eventually("A removed/private video was not reported.") {
            guard case .failed(let message) = events.last else { return false }
            return message.contains("privée")
        }
        try await commandJS("window.fluxFake.state(0);", phase: "playback end", in: view)
        try await eventually("The end of the video was not reported.") { events.last == .ended }

        let oldSession = coordinator.testingSessionID
        events.removeAll()
        coordinator.update(trailer: second, command: TrailerWebCommand(action: .pause), event: record)
        try await eventuallyJS("The replacement video did not load.", in: view,
                              "window.fluxFake && window.fluxFake.options.videoId === 'lmnopqrstuv'")
        try require(coordinator.pageLoads == 2, "A new trailer must load exactly once.")
        try await commandJS("window.webkit.messageHandlers.fluxTrailer.postMessage({session:'\(oldSession)',event:'state',code:1});",
                            phase: "stale session", in: view)
        try await Task.sleep(nanoseconds: 100_000_000)
        try require(events.isEmpty, "A late event from the preceding trailer changed the replacement.")
        try await commandJS("window.fluxFake.ready();", phase: "replacement ready", in: view)
        try await eventually("A command received before ready was lost.") { events.last == .paused }
        try await eventuallyJS("The replacement autoplayed despite a pending pause.", in: view,
                              "window.fluxFake.plays === 0 && window.fluxFake.pauses === 1")

        let count = events.count
        coordinator.stop()
        try await eventuallyJS("Stopping did not discard the player and bridge.", in: view,
                              "document.querySelectorAll('iframe').length === 0 && !(window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.fluxTrailer)")
        coordinator.update(trailer: first, command: TrailerWebCommand(action: .play), event: record)
        try require(coordinator.pageLoads == 2 && events.count == count, "A stopped view accepted new commands or emitted callbacks.")

        let broken = YouTubeTrailerCoordinator()
        broken.testingScriptURL = URL(string: "flux-youtube-missing://iframe_api")!
        var failed = false
        let missing = broken.makeWebView(trailer: first, command: nil) {
            if case .failed = $0 { failed = true }
        }
        window.contentView = missing
        defer { broken.stop() }
        try await eventually("A failed API script left the player waiting indefinitely.") { failed }
    }

    private static func require(_ condition: Bool, _ message: String) throws {
        if !condition { throw TrailerWebSmokeFailure.assertion(message) }
    }
    /// Commands exercise the callback, not its JavaScript return value.
    /// WebKit on the hosted Mac rejected the fixture's undefined result
    /// with WKError 5. Return a supported value and identify any failed step.
    @MainActor private static func commandJS(_ script: String, phase: String, in view: WKWebView) async throws {
        do {
            let result = try await view.evaluateJavaScript(script + "\ntrue;")
            try require(result as? Bool == true, "The command did not acknowledge execution.")
        } catch {
            throw TrailerWebSmokeFailure.assertion("JavaScript step \(phase): \(error)")
        }
    }
    @MainActor private static func eventually(_ message: String, _ predicate: () -> Bool) async throws {
        let deadline = Date().addingTimeInterval(8)
        while !predicate() {
            if Date() > deadline { throw TrailerWebSmokeFailure.assertion(message) }
            try await Task.sleep(nanoseconds: 40_000_000)
        }
    }
    @MainActor private static func eventuallyJS(_ message: String, in view: WKWebView, _ script: String) async throws {
        let deadline = Date().addingTimeInterval(8)
        while true {
            if (try? await view.evaluateJavaScript(script)) as? Bool == true { return }
            if Date() > deadline { throw TrailerWebSmokeFailure.assertion(message) }
            try await Task.sleep(nanoseconds: 40_000_000)
        }
    }

    private static let fakeAPI = """
    window.YT = {Player:function (target, options) {
      const frame = document.createElement('iframe');
      frame.srcdoc = '<!doctype html><html><body>Local player fixture</body></html>';
      document.getElementById(target).replaceWith(frame);
      const api = this;
      const fake = window.fluxFake = {options:options, plays:0, pauses:0};
      fake.ready = function () { options.events.onReady({target:api}); };
      fake.state = function (value) { options.events.onStateChange({target:api, data:value}); };
      fake.error = function (value) { options.events.onError({target:api, data:value}); };
      fake.block = function () { options.events.onAutoplayBlocked({target:api}); };
      api.playVideo = function () { fake.plays++; fake.state(1); };
      api.pauseVideo = function () { fake.pauses++; fake.state(2); };
      api.stopVideo = function () { fake.state(0); };
      api.destroy = function () { frame.remove(); };
    }};
    window.onYouTubeIframeAPIReady();
    """
}
#endif
