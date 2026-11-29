import AppKit
import Combine
import Foundation
import GameController

private enum RemoteTouchSmokeError: Error { case assertion(String) }

private final class LockedCount: @unchecked Sendable {
    private let lock = NSLock()
    private var value = 0
    func increment() { lock.lock(); value += 1; lock.unlock() }
    var count: Int { lock.lock(); defer { lock.unlock() }; return value }
}

/// Real Combine and Game Controller objects, using Apple's writable controller
/// snapshots. This checks observer lifecycle and delivery, not a physical thumb.
@main @MainActor struct RemoteTouchSmoke {
    static func main() async {
        do {
            try await run()
            print("PASS: native remote pose replay, main-thread delivery, release, disconnect, stale callbacks and preserved observers; controller snapshots only, no hardware gesture tested.")
        } catch {
            fputs("FAIL: remote touch smoke: \(error)\n", stderr)
            exit(1)
        }
    }

    private static func require(_ condition: @autoclosure () -> Bool, _ message: String) throws {
        if !condition() { throw RemoteTouchSmokeError.assertion(message) }
    }

    private static func wait(_ message: String, until condition: () -> Bool) async throws {
        let deadline = Date().addingTimeInterval(2)
        while !condition(), Date() < deadline { try await Task.sleep(nanoseconds: 10_000_000) }
        try require(condition(), message)
    }

    private static func close(_ a: CGSize, _ b: CGSize) -> Bool {
        abs(a.width - b.width) < 0.0001 && abs(a.height - b.height) < 0.0001
    }

    private static func run() async throws {
        let touch = RemoteTouch.shared
        let wrongThread = LockedCount(), priorCalls = LockedCount(), buttonCalls = LockedCount()
        var latest = CGSize.zero
        let subscription = touch.leans.sink { value in
            guard Thread.isMainThread else { wrongThread.increment(); return }
            MainActor.assumeIsolated { latest = value }
        }
        defer { subscription.cancel() }

        let controller = GCController.withMicroGamepad()
        guard let pad = controller.microGamepad else { throw RemoteTouchSmokeError.assertion("Snapshot has no micro gamepad") }
        try require(controller.isSnapshot && pad.dpad.isAnalog, "An analog writable snapshot is required")
        pad.reportsAbsoluteDpadValues = false
        pad.dpad.valueChangedHandler = { _, _, _ in priorCalls.increment() }
        pad.buttonA.pressedChangedHandler = { _, _, _ in buttonCalls.increment() }
        NotificationCenter.default.post(name: .GCControllerDidConnect, object: controller)
        defer { NotificationCenter.default.post(name: .GCControllerDidDisconnect, object: controller) }
        try require(pad.reportsAbsoluteDpadValues, "Physical centre must be the coordinate origin")

        pad.dpad.setValueForXAxis(0.35, yAxis: 0.2)
        let resting = CGSize(width: 0.35, height: -0.2)
        try await wait("Snapshot movement was not delivered", until: { close(latest, resting) })
        try require(priorCalls.count > 0, "The pre-existing D-pad observer was replaced")

        var replay: CGSize?
        let newFocus = touch.leans.first().sink { replay = $0 }
        defer { newFocus.cancel() }
        try require(replay.map { close($0, resting) } == true, "A new focused subscriber lost the stationary finger")
        var gentleReplay: CGSize?
        let olderTV = touch.gentleLeans.first().sink { gentleReplay = $0 }
        defer { olderTV.cancel() }
        try await wait("Throttled subscription did not replay the current pose", until: { gentleReplay.map { close($0, resting) } == true })

        pad.buttonA.setValue(1)
        pad.buttonA.setValue(0)
        try await wait("The Select observer must be preserved", until: { buttonCalls.count > 0 })
        pad.dpad.setValueForXAxis(0, yAxis: 0)
        try await wait("Releasing the pad did not restore zero", until: { latest == .zero })

        guard let installedHandler = pad.dpad.valueChangedHandler else { throw RemoteTouchSmokeError.assertion("Missing production observer") }
        DispatchQueue.global(qos: .userInitiated).async { installedHandler(pad.dpad, 0.25, -0.1) }
        try await wait("A background input callback was not moved to main", until: { close(latest, CGSize(width: 0.25, height: 0.1)) })
        try require(wrongThread.count == 0, "A pose reached SwiftUI away from the main thread")

        NotificationCenter.default.post(name: .GCControllerDidDisconnect, object: controller)
        try require(latest == .zero, "Disconnect left the card tilted")
        try require(!pad.reportsAbsoluteDpadValues, "Disconnect did not restore the original pad configuration")
        let priorCount = priorCalls.count
        installedHandler(pad.dpad, -0.9, 0.6)
        try await Task.sleep(nanoseconds: 80_000_000)
        try require(latest == .zero, "A queued callback resurrected a disconnected controller")
        try require(priorCalls.count > priorCount, "The chained original observer stopped receiving input")

        NotificationCenter.default.post(name: .GCControllerDidConnect, object: controller)
        pad.dpad.setValueForXAxis(0.4, yAxis: -0.3)
        try await wait("Reconnect did not deliver a new pose", until: { close(latest, CGSize(width: 0.4, height: 0.3)) })
        installedHandler(pad.dpad, -0.8, 0.8)
        try await Task.sleep(nanoseconds: 80_000_000)
        try require(close(latest, CGSize(width: 0.4, height: 0.3)), "The old connection overwrote the reconnected remote")
        NotificationCenter.default.post(name: NSApplication.willResignActiveNotification, object: nil)
        try require(latest == .zero, "Application deactivation left a stale pose")
        pad.dpad.setValueForXAxis(0.7, yAxis: 0.5)
        try await Task.sleep(nanoseconds: 80_000_000)
        try require(latest == .zero, "Background activity changed the resting pose")
        NotificationCenter.default.post(name: NSApplication.didBecomeActiveNotification, object: nil)
        pad.dpad.setValueForXAxis(0.2, yAxis: 0.1)
        try await wait("Input did not resume after activation", until: { close(latest, CGSize(width: 0.2, height: -0.1)) })
        try require(wrongThread.count == 0, "Pose delivery escaped the main thread")
    }
}
