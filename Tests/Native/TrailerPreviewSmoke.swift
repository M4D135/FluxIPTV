#if os(macOS) && FLUX_TRAILER_PREVIEW_TESTING
import AppKit
import AVFoundation
import Combine
import Darwin
import Foundation

private enum TrailerSmokeFailure: Error, CustomStringConvertible {
    case assertion(String)
    var description: String { switch self { case .assertion(let message): return message } }
}

/// The production controller and a real AVPlayer decode a generated local
/// H.264 video. No account, provider URL or external playback is involved.
@main private struct TrailerPreviewSmoke {
    @MainActor static func main() {
        let application = NSApplication.shared
        application.setActivationPolicy(.accessory)
        Task { @MainActor in
            do {
                guard CommandLine.arguments.count == 2 else {
                    throw TrailerSmokeFailure.assertion("Pass the generated native video fixture as the only argument.")
                }
                try await run(fixture: URL(fileURLWithPath: CommandLine.arguments[1]))
                print("PASS: trailer countdown, native video advances, cancellation, title replacement, pause/resume, end, errors, the next trailer after one that does not answer and decoder cleanup.")
                print("Generated local AVFoundation video only; public trailer availability and YouTube playback were not tested here.")
                exit(0)
            } catch {
                fputs("FAIL: \(error)\n", stderr)
                exit(1)
            }
        }
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 90_000_000_000)
            fputs("FAIL: trailer preview smoke exceeded its 90-second deadline.\n", stderr)
            exit(1)
        }
        application.run()
    }

    @MainActor private static func run(fixture: URL) async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("flux-trailer-smoke-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let firstURL = root.appendingPathComponent("first.mp4")
        let secondURL = root.appendingPathComponent("second.mp4")
        let missingURL = root.appendingPathComponent("missing.mp4")
        try FileManager.default.copyItem(at: fixture, to: firstURL)
        try FileManager.default.copyItem(at: fixture, to: secondURL)
        let duration = try await AVURLAsset(url: firstURL).load(.duration).seconds
        try require(duration.isFinite && duration > 8, "The local trailer fixture is too short or unreadable.")

        let preview = TrailerPreviewController()
        defer { preview.stop() }
        var allocations: [(url: URL?, at: TimeInterval)] = []
        let decoderObservation = preview.$player.sink { candidate in
            guard let candidate else { return }
            allocations.append(((candidate.currentItem?.asset as? AVURLAsset)?.url, ProcessInfo.processInfo.systemUptime))
        }
        defer { decoderObservation.cancel() }

        // Cancel before the automatic handoff. Going beyond its former
        // deadline must neither present a player nor allocate a decoder.
        preview.schedule(.native(firstURL))
        try require(preview.phase == .countdown && preview.countdownStartedAt != nil,
                    "Scheduling did not expose the countdown for its progress bar.")
        try require(preview.player == nil && !preview.isPresented, "The trailer was presented before the countdown.")
        try await wait(0.25)
        preview.cancelCountdown()
        try require(preview.phase == .idle && preview.countdownStartedAt == nil, "Cancel did not reset the countdown state.")
        try await wait(3.1)
        try require(preview.player == nil && !preview.isPresented && allocations.isEmpty,
                    "A cancelled countdown still allocated or presented a trailer.")

        // Replace the title during a countdown. Its old deadline cannot
        // start the replacement early, and its old URL cannot reach it.
        preview.schedule(.native(firstURL))
        try await wait(0.55)
        let replacementAt = ProcessInfo.processInfo.systemUptime
        preview.schedule(.native(secondURL))
        try require(preview.player == nil && preview.phase == .countdown, "Replacing the title skipped its countdown.")
        try await eventually("The stable title never reached actual native playback.") { preview.phase == .playing }
        guard let player = preview.player, let allocatedAt = allocations.first?.at else {
            throw TrailerSmokeFailure.assertion("PLAYING was reported without a native player allocation.")
        }
        try require(allocations.count == 1, "Both the cancelled and current titles allocated a decoder.")
        try require(allocatedAt - replacementAt >= TrailerPreviewController.countdownDuration - 0.02,
                    "The replacement started before its full countdown (\(allocatedAt - replacementAt)s).")
        try require((player.currentItem?.asset as? AVURLAsset)?.url == secondURL, "The cancelled title's URL reached playback.")
        try require(preview.isPresented && player.timeControlStatus == .playing, "The visible phase does not match AVPlayer's real transport.")
        let initialTime = player.currentTime().seconds
        try await eventually("The video is marked playing, but its media clock never advances.") {
            player.currentTime().seconds > initialTime + 0.15
        }
        print("PASS: delayed native playback starts after \(String(format: "%.2f", allocatedAt - replacementAt))s and the media clock advances.")

        preview.togglePlayback()
        try require(preview.phase == .paused && player.rate == 0, "Pause did not reach the actual AVPlayer.")
        let pausedAt = player.currentTime().seconds
        try await wait(0.35)
        try require(abs(player.currentTime().seconds - pausedAt) < 0.12, "The supposedly paused decoder continues advancing.")
        preview.togglePlayback()
        try await eventually("Resume did not restore actual native playback.") {
            preview.phase == .playing && player.timeControlStatus == .playing && player.currentTime().seconds > pausedAt + 0.15
        }

        // Replacing a playing title immediately disposes its decoder.
        // A following title without a playable trailer cancels the new
        // countdown instead of allowing the old title to play over it.
        preview.schedule(.native(firstURL))
        try require(preview.player == nil && player.currentItem == nil && player.rate == 0,
                    "Changing title kept the previous decoder attached or playing.")
        preview.schedule(.unavailable)
        try await wait(3.1)
        try require(preview.phase == .idle && preview.player == nil && !preview.isPresented,
                    "A title without a trailer inherited its predecessor's pending video.")

        // The explicit button starts immediately; Stop releases both the
        // item and its transport, and never schedules an automatic replay.
        preview.start(.native(firstURL))
        try require(preview.phase == .loading && preview.isPresented && preview.countdownStartedAt == nil,
                    "Explicit playback incorrectly reused the automatic countdown.")
        try await eventually("Explicit playback did not start.") { preview.phase == .playing }
        let stoppedPlayer = preview.player
        preview.stop()
        try require(preview.phase == .idle && !preview.isPresented && preview.player == nil,
                    "Stopping the trailer did not return the controller to idle.")
        try require(stoppedPlayer?.currentItem == nil && stoppedPlayer?.rate == 0, "Stop retained a native decoder.")
        let afterStop = allocations.count
        try await wait(3.1)
        try require(preview.phase == .idle && allocations.count == afterStop, "The trailer relaunched after Stop.")

        // A real missing file fails in AVFoundation. It must not be
        // disguised as PLAYING or as a successful return to the fiche.
        preview.start(.native(missingURL))
        try await eventually("The invalid native trailer never reported failure.") { preview.phase == .failed }
        try require(preview.player == nil && preview.isPresented && !(preview.errorMessage ?? "").isEmpty,
                    "Native failure left a decoder or hid the error from the trailer screen.")
        preview.togglePlayback()
        try await wait(0.25)
        try require(preview.phase == .failed && preview.player == nil, "A late transport callback masked the native error.")

        preview.start(.native(secondURL))
        try await eventually("Retry did not recover from the native error.") { preview.phase == .playing }
        try require(preview.errorMessage == nil, "The recovered video still displays its previous error.")
        guard let endingPlayer = preview.player else { throw TrailerSmokeFailure.assertion("Retry has no player.") }
        let sought = await endingPlayer.seek(to: CMTime(seconds: duration - 0.2, preferredTimescale: 600),
                                            toleranceBefore: .zero, toleranceAfter: .zero)
        try require(sought, "Cannot seek the generated video near its real end.")
        try await eventually("The native end notification did not finish the trailer.") { preview.phase == .finished }
        try require(endingPlayer.rate == 0 && preview.isPresented, "The finished trailer is still advancing or lost its return controls.")
        preview.stop()
        try require(endingPlayer.currentItem == nil, "Closing the ended trailer retained its decoder.")

        // A trailer that does not answer gives way to the next one, in its
        // order, and nothing but a trailer is ever opened.
        preview.start([.native(missingURL), .unavailable, .native(secondURL)])
        let abandoned = preview.generation
        try await eventually("The next trailer did not follow the one that failed.") { preview.phase == .playing }
        try require((preview.player?.currentItem?.asset as? AVURLAsset)?.url == secondURL, "Another trailer than the next one plays.")
        try require(preview.generation != abandoned && preview.isPresented && preview.errorMessage == nil,
                    "The trailer left behind still speaks, or its failure is displayed.")
        preview.stop()
        // Nobody asked for anything: one that fails by itself leaves the artwork without a word.
        preview.schedule { [.native(missingURL)] }
        try await wait(TrailerPreviewController.countdownDuration + 0.2)
        try await eventually("An automatic trailer that fails stays on screen.") { preview.phase == .idle }
        try require(!preview.isPresented && preview.errorMessage == nil && preview.player == nil, "An automatic failure is displayed.")
        preview.start([.unavailable])
        try require(preview.phase == .idle && !preview.isPresented, "No trailer opened something.")

        // Controller events also have a generation: a terminal web error
        // cannot be erased by an already queued success callback. This is
        // event routing only, not a claim of public YouTube playback.
        guard let video = YouTubeTrailer(videoID: "abcdefghijk") else { throw TrailerSmokeFailure.assertion("Invalid local test video ID.") }
        preview.start(.youtube(video))
        let webGeneration = preview.generation
        preview.receive(.failed("Fixture failure"), generation: webGeneration)
        preview.receive(.playing, generation: webGeneration)
        try require(preview.phase == .failed && preview.errorMessage == "Fixture failure", "A late web callback erased a terminal failure.")
        preview.stop()
        preview.receive(.playing, generation: webGeneration)
        try require(preview.phase == .idle && !preview.isPresented, "An old web generation reopened a stopped trailer.")

        // A parent disappearing unexpectedly still releases the actual
        // item even if a display surface retains the AVPlayer temporarily.
        var disposable: TrailerPreviewController? = TrailerPreviewController()
        disposable?.start(.native(firstURL))
        try await eventually("The disposable controller did not start.") { disposable?.phase == .playing }
        let retainedPlayer = disposable?.player
        weak var disposed = disposable
        disposable = nil
        try await eventually("Deinitializing the controller left its decoder playing or retained the controller.") {
            disposed == nil && retainedPlayer?.currentItem == nil && retainedPlayer?.rate == 0
        }
    }

    private static func require(_ condition: Bool, _ message: String) throws {
        if !condition { throw TrailerSmokeFailure.assertion(message) }
    }
    private static func wait(_ seconds: Double) async throws {
        try await Task.sleep(nanoseconds: UInt64(seconds * 1_000_000_000))
    }
    @MainActor private static func eventually(_ message: String, _ predicate: () -> Bool) async throws {
        let deadline = ProcessInfo.processInfo.systemUptime + 12
        while !predicate() {
            if ProcessInfo.processInfo.systemUptime > deadline { throw TrailerSmokeFailure.assertion(message) }
            try await wait(0.05)
        }
    }
}
#endif
