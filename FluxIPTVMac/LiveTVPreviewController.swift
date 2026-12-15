import AVFoundation
import Combine
import Foundation
#if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
import VLCKit
#if os(macOS)
import AppKit
// The platform view type of the preview surface. Internal, because the tile
// and the column (LiveTVComponents.swift) hand their output view to
// attachVLCSurface(_:); named apart from the main player's PlatformVideoView
// so both files can be compiled apart by the preview smokes.
typealias PreviewVideoView = NSView
#else
import UIKit
typealias PreviewVideoView = UIView
#endif

/// Owns one retired preview decoder, on the pattern of the main player's
/// retired VLC sessions: access moves from the main actor to the release
/// queue after polling has finished; a stopped preview never blocks the UI
/// thread, and VLCKit's asynchronous stop cannot outlive its decoder.
private final class RetiredPreviewVLCSession: @unchecked Sendable {
    private var decoder: VLCMediaPlayer?
    @MainActor private var output: PreviewVideoView?

    @MainActor init(_ decoder: VLCMediaPlayer, output: PreviewVideoView?) {
        self.decoder = decoder
        self.output = output
    }

    @MainActor func releaseWhenStopped() {
        Task { @MainActor in
            var looks = 0
            repeat {
                looks += 1
                try? await Task.sleep(nanoseconds: looks < 50 ? 100_000_000 : 1_000_000_000)
            } while decoder?.state != .stopped || decoder?.hasVideoOut == true
            // VLC 3 reports stopped before its input worker finishes. The last
            // release waits for that worker; it must not block the UI thread.
            DispatchQueue.global(qos: .utility).async { [self] in
                decoder = nil
                // The old drawable stays alive through the decoder's actual
                // destruction, then AppKit/UIKit releases it on the main thread.
                DispatchQueue.main.async { [self] in output = nil }
            }
        }
    }
}
#endif

/// One decoder for the selected TV channel, owned by the catalogue rather than
/// by its cells. Selection changes cancel both the delay and the previous item.
@MainActor final class LiveTVPreviewController: ObservableObject {
    enum Phase: Equatable { case idle, waiting, loading, playing, failed }
    #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
    /// Which decoder reads the selected channel. The native reader comes
    /// first; VLCKit takes an address it cannot read, or one it fails to open.
    enum Engine: Equatable { case none, native, vlc }
    @Published private(set) var engine: Engine = .none
    /// Not published: no view watches the decoder itself, they watch `engine`.
    /// Plain storage, because deinit cannot touch a published wrapper.
    private(set) var vlcPlayer: VLCMediaPlayer?
    #endif
    @Published private(set) var player: AVPlayer?
    @Published private(set) var phase: Phase = .idle
    @Published private(set) var isMuted = true
    /// The player and its status belong to one channel, including URL failures
    /// that happen before a playback request can be scheduled.
    @Published private(set) var previewedItemID: String?

    private struct Request: Equatable {
        let id: String
        let urls: [URL]
        let delay: LiveTVPreviewDelay
        let enabled: Bool
        let apple: Bool
    }
    private var request: Request?
    private var generation = UUID()
    private(set) var attempt = UUID()
    private var delayTask: Task<Void, Never>?
    private var timeoutTask: Task<Void, Never>?
    private var itemObservation: NSKeyValueObservation?
    private var sizeObservation: NSKeyValueObservation?
    private var transportObservation: NSKeyValueObservation?
    /// Runs while a stream plays without a picture.
    private var pictureTask: Task<Void, Never>?
    /// The addresses of the channel previewed that were read without a picture.
    private var blind: Set<URL> = []
    private var failureObserver: NSObjectProtocol?
    private var endObserver: NSObjectProtocol?
    private var playerCleanup: (@MainActor @Sendable () -> Void)?
    #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
    /// The view VLCKit draws into, offered by the tile or the column once the
    /// decoder is VLCKit. Weak: the view outlives neither the preview nor the
    /// decoder that was asked to draw into it.
    private weak var vlcSurface: PreviewVideoView?
    private var vlcSurfaceAttempt: UUID?
    /// The media of a decoder that waits for its picture's view: no surface,
    /// no video output, and a preview would wait in the dark.
    private var vlcPending: URL?
    private var vlcPendingIndex = 0
    private var vlcPendingTask: Task<Void, Never>?
    private var vlcWatchTask: Task<Void, Never>?
    #endif

    /// `apple`: false for a channel whose picture the player of Apple has not
    /// shown before. VLCKit then opens it at once.
    func schedule(id: String, urls: [URL], delay: LiveTVPreviewDelay, enabled: Bool = true, apple: Bool = true) {
        guard !Task.isCancelled else { return }
        #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
        // VLCKit reads a bare transport stream that AVPlayer cannot: its
        // address is kept and handed to VLCKit when the tile asks for it.
        // A transport stream first, where VLCKit is to read it: the HLS of the
        // same channel comes by whole segments, later.
        let ordered = apple ? urls : urls.filter { $0.pathExtension.lowercased() == "ts" } + urls.filter { $0.pathExtension.lowercased() != "ts" }
        let next = Request(id: id, urls: Array(ordered.prefix(3)), delay: delay, enabled: enabled, apple: apple)
        #else
        // AVPlayer reads a transport stream inside HLS only: its bare address
        // would cost the provider a connection for nothing.
        let readable = urls.filter { $0.pathExtension.lowercased() != "ts" }
        let next = Request(id: id, urls: Array((readable.isEmpty ? urls : readable).prefix(3)), delay: delay, enabled: enabled, apple: true)
        #endif
        guard request != next else { return }
        // Moving to another tile during the delay never goes through idle.
        reset(for: id)
        request = next
        let nextPhase: Phase = !enabled ? .idle : next.urls.isEmpty ? .failed : .waiting
        if phase != nextPhase { phase = nextPhase }
        guard nextPhase == .waiting else { return }
        let token = generation
        delayTask = Task { @MainActor [weak self] in
            do { try await Task.sleep(nanoseconds: UInt64(delay.rawValue) * 1_000_000_000) }
            catch { return }
            guard let self, !Task.isCancelled, self.generation == token else { return }
            self.delayTask = nil
            self.start(index: 0, generation: token)
        }
    }

    /// A published value written again tells every view that watches this
    /// preview to rebuild: a preview already stopped is left as it is.
    func stop() {
        reset(for: nil)
        if phase != .idle { phase = .idle }
    }

    private func reset(for id: String?) {
        generation = UUID()
        request = nil
        blind = []
        delayTask?.cancel(); delayTask = nil
        if hasActiveDecoder { releasePlayer() }
        if previewedItemID != id { previewedItemID = id }
        if !isMuted { isMuted = true }
    }

    /// The mute command belongs to the preview while any decoder reads it,
    /// the native reader or VLCKit.
    var hasActiveDecoder: Bool {
        #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
        if engine != .none { return true }
        #endif
        return player != nil
    }

    /// Transfer ownership of the open connection from the tile to the full-size player.
    /// One that still opens goes too: pressed at once, a channel was opened twice.
    func takePlayingPlayer(for id: String) -> AVPlayer? {
        #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
        // A VLCKit preview cannot transfer its decoder: the full player opens
        // its own session over the addresses, and this preview is stopped.
        if engine == .vlc { return nil }
        #endif
        guard previewedItemID == id, let active = player, let item = active.currentItem,
              phase == .playing ? item.status == .readyToPlay : phase == .loading && item.status != .failed else { return nil }
        playerCleanup = nil
        stop()
        return active
    }

    /// What the tile of this channel could not show: the player begins with
    /// something else.
    func blindURLs(for id: String) -> Set<URL> { previewedItemID == id ? blind : [] }

    func markUnavailable(id: String) {
        guard !Task.isCancelled else { return }
        reset(for: id)
        if phase != .failed { phase = .failed }
    }

    func toggleMuted() {
        isMuted.toggle()
        player?.isMuted = isMuted
        #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
        vlcPlayer?.audio?.isMuted = isMuted
        #endif
    }

    private func start(index: Int, generation token: UUID) {
        guard generation == token, let request, request.enabled, request.urls.indices.contains(index) else { return }
        releasePlayer()
        let attemptToken = UUID()
        attempt = attemptToken
        phase = .loading
        let url = request.urls[index]
        #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
        // A bare transport stream, or an address the native reader has already
        // read without a picture, goes to VLCKit from the start.
        if url.pathExtension.lowercased() == "ts" || blind.contains(url) || !request.apple {
            startVLC(index: index, url: url, generation: token)
            return
        }
        #endif
        startNative(index: index, url: url, generation: token, attempt: attemptToken)
    }

    private func startNative(index: Int, url: URL, generation token: UUID, attempt attemptToken: UUID) {
        #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
        engine = .native
        #endif
        let item = AVPlayerItem(url: url)
        item.preferredPeakBitRate = 2_000_000
        item.preferredForwardBufferDuration = 2
        // A tile does not need a 4K adaptive rendition. This is an AVPlayer
        // preference, not a transcode; the main player keeps its full quality.
        item.preferredMaximumResolution = CGSize(width: 1280, height: 720)
        let candidate = AVPlayer()
        candidate.isMuted = isMuted
        candidate.preventsDisplaySleepDuringVideoPlayback = false
        candidate.automaticallyWaitsToMinimizeStalling = true
        candidate.actionAtItemEnd = .pause
        player = candidate
        playerCleanup = { @MainActor [candidate] in
            candidate.pause()
            candidate.replaceCurrentItem(with: nil)
        }
        itemObservation = item.observe(\.status, options: [.new]) { [weak self, weak item] _, _ in
            Task { @MainActor [weak self, weak item] in
                guard let self, let item, self.generation == token, self.attempt == attemptToken,
                      self.player?.currentItem === item, item.status == .failed else { return }
                // A server that refuses for now, as while it still counts the
                // tile before, or a cut of the network: nothing of the channel.
                let setback = LiveStreamMemory.Setback(silent: false, status: item.errorLog()?.events.last?.errorStatusCode,
                                                       transient: OnDemandRecovery.isTransient(item.error))
                self.nativeFailed(after: index, generation: token, attempt: attemptToken, late: setback == .passing)
            }
        }
        transportObservation = candidate.observe(\.timeControlStatus, options: [.new]) { [weak self, weak candidate] _, _ in
            Task { @MainActor [weak self, weak candidate] in
                guard let self, let candidate, self.generation == token, self.attempt == attemptToken,
                      self.player === candidate else { return }
                if candidate.timeControlStatus == .playing {
                    self.settlePicture(index: index, generation: token, attempt: attemptToken)
                } else if candidate.timeControlStatus == .waitingToPlayAtSpecifiedRate {
                    if self.phase != .loading { self.phase = .loading }
                    self.armTimeout(index: index, generation: token, attempt: attemptToken)
                }
            }
        }
        sizeObservation = item.observe(\.presentationSize, options: [.new]) { [weak self, weak item] _, _ in
            Task { @MainActor [weak self, weak item] in
                guard let self, let item, self.generation == token, self.attempt == attemptToken,
                      self.player?.currentItem === item, self.player?.timeControlStatus == .playing else { return }
                self.settlePicture(index: index, generation: token, attempt: attemptToken)
            }
        }
        failureObserver = NotificationCenter.default.addObserver(forName: .AVPlayerItemFailedToPlayToEndTime, object: item, queue: .main) { [weak self, weak item] _ in
            Task { @MainActor [weak self, weak item] in
                guard let self, let item, self.generation == token, self.attempt == attemptToken,
                      self.player?.currentItem === item else { return }
                self.nativeFailed(after: index, generation: token, attempt: attemptToken, late: item.presentationSize.width > 0)
            }
        }
        endObserver = NotificationCenter.default.addObserver(forName: .AVPlayerItemDidPlayToEndTime, object: item, queue: .main) { [weak self, weak item] _ in
            Task { @MainActor [weak self, weak item] in
                guard let self, let item, self.generation == token, self.attempt == attemptToken,
                      self.player?.currentItem === item else { return }
                // A live preview that ends must not keep advertising a frozen
                // final frame as live. Try its remaining URL, then show failure.
                // A stream that ended without ever showing a picture is one the
                // native reader cannot read at all: VLCKit takes it.
                if item.presentationSize.width == 0 {
                    self.nativeFailed(after: index, generation: token, attempt: attemptToken)
                } else {
                    self.advance(after: index, generation: token)
                }
            }
        }
        candidate.replaceCurrentItem(with: item)
        armTimeout(index: index, generation: token, attempt: attemptToken)
        candidate.play()
    }

    private func armTimeout(index: Int, generation token: UUID, attempt attemptToken: UUID) {
        guard timeoutTask == nil else { return }
        #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
        let anotherEngine = true
        #else
        let anotherEngine = false
        #endif
        timeoutTask = Task { @MainActor [weak self] in
            let started = ProcessInfo.processInfo.systemUptime
            while true {
                do { try await Task.sleep(nanoseconds: 500_000_000) } catch { return }
                guard let self, !Task.isCancelled, self.generation == token, self.attempt == attemptToken,
                      self.phase == .loading else { return }
                let patience = LivePatience.tile(hears: self.hearsStream, anotherEngine: anotherEngine, modest: FluxDeviceClass.current.modest)
                guard ProcessInfo.processInfo.systemUptime - started >= patience else { continue }
                self.nativeFailed(after: index, generation: token, attempt: attemptToken, late: anotherEngine)
                return
            }
        }
    }

    /// The playlist or the first segment of the channel has arrived.
    private var hearsStream: Bool {
        guard let item = player?.currentItem else { return false }
        return item.status == .readyToPlay || !item.loadedTimeRanges.isEmpty
            || (item.accessLog()?.events.last?.numberOfBytesTransferred ?? 0) > 0
    }

    /// A tile says "EN DIRECT" over a picture only: some channels give
    /// AVPlayer their sound and nothing else, and their tile was black.
    private func settlePicture(index: Int, generation token: UUID, attempt attemptToken: UUID) {
        guard let item = player?.currentItem else { return }
        if item.presentationSize.width > 0 {
            timeoutTask?.cancel(); timeoutTask = nil
            pictureTask?.cancel(); pictureTask = nil
            if phase != .playing { phase = .playing }
            return
        }
        // The player can report playing with neither a picture nor a
        // moving clock. Keep a deadline independent of the media clock.
        if phase != .loading { phase = .loading }
        armTimeout(index: index, generation: token, attempt: attemptToken)
        guard pictureTask == nil else { return }
        // The same rule as the full player: its clock does not start before
        // the first picture of a stream it can show.
        pictureTask = Task { @MainActor [weak self] in
            var alone = SoundAlone()
            let patience = LivePatience.picture(announced: false, by: .native, anotherAttempt: true)
            while true {
                do { try await Task.sleep(nanoseconds: 300_000_000) } catch { return }
                guard let self, !Task.isCancelled, self.generation == token, self.attempt == attemptToken, let player = self.player else { return }
                if player.timeControlStatus == .playing, alone.read(player.currentTime().seconds) >= patience { break }
            }
            guard let self else { return }
            self.pictureTask = nil
            self.nativeFailed(after: index, generation: token, attempt: attemptToken)
        }
    }

    /// The native reader failed, or showed no picture on this address: with
    /// VLCKit linked, the same address goes to VLCKit, the AVPlayer fully
    /// closed first; elsewhere the next address is tried.
    /// `late`: it has only taken its time, or met a bad moment, and the player
    /// is not told that it cannot read the channel. It was, after three
    /// seconds: the channel, then its whole category, opened with VLC from
    /// there on (David, 13/12: « le flux est saccadé sur toutes les chaines »).
    private func nativeFailed(after index: Int, generation token: UUID, attempt attemptToken: UUID, late: Bool = false) {
        guard generation == token, attempt == attemptToken, let request, request.urls.indices.contains(index) else { return }
        let url = request.urls[index]
        // The address was read without a picture by the native reader: the
        // main player will avoid the native reader for it too.
        if !late { blind.insert(url) }
        #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
        // A callback that outlived the handover belongs to a decoder that is
        // already gone: only the native reader's own failures hand over. The
        // VLCKit attempt reports its own failure to the next address.
        guard engine == .native else { return }
        startVLC(index: index, url: url, generation: token)
        #else
        advance(after: index, generation: token)
        #endif
    }

    #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
    /// VLCKit reads what AVPlayer cannot: a bare transport stream, or a stream
    /// whose codecs the native reader refuses. The AVPlayer is fully closed
    /// before VLCKit opens: one connection at a time, as the main player keeps
    /// it. The decoder plays once its picture has a view on screen.
    private func startVLC(index: Int, url: URL, generation token: UUID) {
        guard generation == token, let request, request.enabled else { return }
        closeNativePlayer()
        // Every callback of the native reader that just failed is stale: a new
        // attempt token retires them, so its timeout can no longer advance
        // past the decoder that replaced it.
        attempt = UUID()
        let vlcAttempt = attempt
        engine = .vlc
        phase = .loading
        vlcPending = url
        vlcPendingIndex = index
        vlcPendingTask?.cancel()
        vlcPendingTask = Task { @MainActor [weak self] in
            do { try await Task.sleep(nanoseconds: 5_000_000_000) } catch { return }
            guard let self, !Task.isCancelled, self.generation == token, self.attempt == vlcAttempt,
                  self.vlcPending != nil else { return }
            self.vlcPending = nil
            self.advance(after: index, generation: token)
        }
        openPendingVLC()
    }

    private func openPendingVLC() {
        guard engine == .vlc, let url = vlcPending, let surface = vlcSurface,
              vlcSurfaceAttempt == nil || vlcSurfaceAttempt == attempt,
              surface.window != nil, surface.bounds.width >= 32, surface.bounds.height >= 32 else { return }
        vlcPending = nil
        vlcPendingTask?.cancel(); vlcPendingTask = nil
        let candidate: VLCMedia? = VLCMedia(url: url)
        guard let media = candidate else {
            advance(after: vlcPendingIndex, generation: generation)
            return
        }
        let player = VLCMediaPlayer()
        vlcPlayer = player
        player.audio?.isMuted = isMuted
        player.drawable = surface
        player.media = media
        player.play()
        vlcWatch(index: vlcPendingIndex, media: media, generation: generation, attempt: attempt)
    }

    /// The view the tile or the column offers for the picture of VLCKit.
    func attachVLCSurface(_ view: PreviewVideoView, for token: UUID? = nil) {
        // A queued layout can arrive after this tile left the window.
        if let token, token != attempt { return }
        guard view.window != nil, view.bounds.width >= 32, view.bounds.height >= 32 else { return }
        vlcSurfaceAttempt = token
        guard vlcSurface !== view else { openPendingVLC(); return }
        vlcSurface = view
        guard engine == .vlc else { return }
        if let player = vlcPlayer { player.drawable = view }
        openPendingVLC()
    }

    /// "EN DIRECT" over a real picture only: VLCKit says whether it has a
    /// video output and how many pictures it displayed, never on sound alone
    /// or a black rectangle. A preview that ends must not keep advertising a
    /// frozen final frame as live.
    private func vlcWatch(index: Int, media: VLCMedia, generation token: UUID, attempt attemptToken: UUID) {
        vlcWatchTask?.cancel()
        vlcWatchTask = Task { @MainActor [weak self] in
            let deadline = Date().addingTimeInterval(4.5)
            var shown = false, since = Date.distantFuture
            var frozen = Standstill()
            while !Task.isCancelled {
                // While opening, its sound may still appear and need muting.
                let settled = shown && Date().timeIntervalSince(since) > 5
                try? await Task.sleep(nanoseconds: settled ? 1_000_000_000 : 120_000_000)
                guard let self, self.generation == token, self.attempt == attemptToken, let player = self.vlcPlayer else { return }
                if player.state == .error { self.advance(after: index, generation: token); return }
                // The retired decoder is gone before it can be seen stopped;
                // a stopped decoder here ended by itself.
                if shown, Self.hasStopped(player.state) { self.advance(after: index, generation: token); return }
                if let audio = player.audio, audio.isMuted != self.isMuted { audio.isMuted = self.isMuted }
                #if os(tvOS)
                // VLCKit holds the screen saver back as long as it shows a
                // picture. A preview lets the television rest, as that of the
                // player of Apple does: left there, it played all night.
                if shown, UIApplication.shared.isIdleTimerDisabled { UIApplication.shared.isIdleTimerDisabled = false }
                #endif
                if settled {
                    // VLC can keep reporting playback over the last frozen frame.
                    #if os(macOS)
                    let visible = self.vlcSurface?.window?.occlusionState.contains(.visible) == true
                    #else
                    let visible = self.vlcSurface?.window != nil && UIApplication.shared.applicationState == .active
                    #endif
                    let frames = Int(media.statistics.displayedPictures)
                    if frozen.read([frames], expected: visible && player.state != .paused, at: ProcessInfo.processInfo.systemUptime) >= 12 {
                        self.advance(after: index, generation: token)
                        return
                    }
                } else if !shown {
                    if player.hasVideoOut, media.statistics.displayedPictures > 0 {
                        if self.phase != .playing { self.phase = .playing }
                        shown = true; since = Date()
                    } else if Date() >= deadline {
                        self.advance(after: index, generation: token)
                        return
                    }
                }
            }
        }
    }

    #if os(macOS)
    /// VLCKit 3 says « ended » of a stream that its provider closed.
    private static func hasStopped(_ state: VLCMediaPlayerState) -> Bool { state == .stopped || state == .ended }
    #else
    private static func hasStopped(_ state: VLCMediaPlayerState) -> Bool { state == .stopped }
    #endif

    /// stop() is asynchronous in VLCKit and a queued play must never outlive
    /// the selection that replaced it: the decoder is stopped at once and
    /// released only when its input worker has finished, off the UI thread.
    private func retireVLC() {
        vlcPending = nil
        vlcPendingTask?.cancel(); vlcPendingTask = nil
        vlcWatchTask?.cancel(); vlcWatchTask = nil
        guard let retiring = vlcPlayer else { return }
        vlcPlayer = nil
        Self.stopDecoder(retiring)
    }

    private static func stopDecoder(_ retiring: VLCMediaPlayer) {
        let output = retiring.drawable as? PreviewVideoView
        // VLCKit 3 queues play(). The drawable setter synchronizes that queue,
        // so a queued play cannot run after this stop request.
        retiring.drawable = output
        retiring.stop()
        RetiredPreviewVLCSession(retiring, output: output).releaseWhenStopped()
    }
    #endif

    private func advance(after index: Int, generation token: UUID) {
        guard generation == token, let request else { return }
        if request.urls.indices.contains(index + 1) { start(index: index + 1, generation: token) }
        else { releasePlayer(); phase = .failed }
    }

    /// Closes the native reader completely: pause, item released, every
    /// observation and notification removed. Zero double connection.
    private func closeNativePlayer() {
        timeoutTask?.cancel(); timeoutTask = nil
        pictureTask?.cancel(); pictureTask = nil
        itemObservation?.invalidate(); itemObservation = nil
        sizeObservation?.invalidate(); sizeObservation = nil
        transportObservation?.invalidate(); transportObservation = nil
        if let failureObserver { NotificationCenter.default.removeObserver(failureObserver) }
        failureObserver = nil
        if let endObserver { NotificationCenter.default.removeObserver(endObserver) }
        endObserver = nil
        let cleanup = playerCleanup
        playerCleanup = nil
        cleanup?()
        if player != nil { player = nil }
    }

    private func releasePlayer() {
        attempt = UUID()
        closeNativePlayer()
        #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
        retireVLC()
        if engine != .none { engine = .none }
        // Standalone hosts can span attempts. SwiftUI supplies a fresh
        // surface per attempt while VLC still owns the retiring one.
        #endif
    }

    deinit {
        delayTask?.cancel(); timeoutTask?.cancel(); pictureTask?.cancel()
        itemObservation?.invalidate(); sizeObservation?.invalidate(); transportObservation?.invalidate()
        if let failureObserver { NotificationCenter.default.removeObserver(failureObserver) }
        if let endObserver { NotificationCenter.default.removeObserver(endObserver) }
        #if os(tvOS) || (os(macOS) && FLUX_MAC_VLC)
        vlcPendingTask?.cancel(); vlcWatchTask?.cancel()
        if let decoder = vlcPlayer {
            Task { @MainActor [decoder] in Self.stopDecoder(decoder) }
        }
        #endif
        if let cleanup = playerCleanup { Task { @MainActor [cleanup] in cleanup() } }
    }
}
