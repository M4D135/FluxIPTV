import AVFoundation
import Combine
#if os(tvOS)
import VLCKit
#endif
import Foundation

/// The decoder belongs to one visible fiche. It never records a trailer as a
/// watched film, changes the main player's history, or survives leaving it.
@MainActor final class TrailerPreviewController: ObservableObject {
    enum Phase: String { case idle, countdown, loading, playing, paused, failed, finished }

    @Published private(set) var phase: Phase = .idle
    @Published private(set) var countdownStartedAt: Date?
    @Published private(set) var isPresented = false
    @Published private(set) var player: AVPlayer?
    @Published private(set) var youtube: YouTubeTrailer?
    @Published private(set) var webCommand: TrailerWebCommand?
    @Published private(set) var errorMessage: String?
    private(set) var generation = UUID()
    /// How long a fiche waits before it plays its trailer or its excerpt by
    /// itself: "mets pas 3s extrait film serie, plutot 5s" (David, 2/12).
    static let countdownDuration: TimeInterval = 5

    private var alternateExcerpt: URL?
    private var countdownTask: Task<Void, Never>?
    private var timeoutTask: Task<Void, Never>?
    #if os(tvOS)
    @Published private(set) var vlcExcerpt: VLCMediaPlayer?
    private var excerptMonitor: Task<Void, Never>?
    #endif
    private var itemObservation: NSKeyValueObservation?
    private var transportObservation: NSKeyValueObservation?
    private var endObserver: NSObjectProtocol?
    private var failureObserver: NSObjectProtocol?
    private var playerCleanup: (@MainActor @Sendable () -> Void)?

    /// Whether a video of YouTube plays inside the application: a television has no web view.
    static var playsYouTube: Bool {
        #if os(tvOS)
        false
        #else
        true
        #endif
    }

    static func supports(_ route: TrailerPreviewRoute) -> Bool {
        switch route {
        case .native, .excerpt: return true
        #if !os(tvOS)
        case .youtube: return true
        #endif
        default: return false
        }
    }

    func schedule(_ route: TrailerPreviewRoute, fallback: URL? = nil) {
        guard Self.supports(route) else { stop(); return }
        schedule { (route, fallback) }
    }

    /// The countdown, then what `current` names when it ends: a trailer
    /// found on line during the countdown is the one that plays.
    func schedule(_ current: @escaping @MainActor () -> (route: TrailerPreviewRoute, fallback: URL?)) {
        stop()
        let token = generation
        countdownStartedAt = Date()
        phase = .countdown
        countdownTask = Task { @MainActor [weak self] in
            do { try await Task.sleep(nanoseconds: UInt64(Self.countdownDuration * 1_000_000_000)) }
            catch { return }
            guard let self, !Task.isCancelled, self.generation == token else { return }
            let now = current()
            guard Self.supports(now.route) else { self.stop(); return }
            self.start(now.route, fallback: now.fallback)
        }
    }

    /// Any deliberate action cancels the automatic transition. Starting the
    /// video remains possible with the explicit Bande-annonce button.
    func cancelCountdown() {
        guard phase == .countdown else { return }
        stop()
    }

    func start(_ route: TrailerPreviewRoute, fallback: URL? = nil) {
        stop()
        guard Self.supports(route) else { return }
        let token = generation
        // A video that does not answer and a trailer that does not play
        // both give way to the excerpt of the film; the excerpt has no other.
        switch route {
        case .youtube, .native: alternateExcerpt = fallback
        default: break
        }
        isPresented = true
        phase = .loading
        switch route {
        case .native(let url):
            startNative(url, token: token, excerpt: false)
        case .excerpt(let url):
            startNative(url, token: token, excerpt: true)
        #if !os(tvOS)
        case .youtube(let video):
            youtube = video
            armTimeout(token)
        #endif
        default: break
        }
    }

    func togglePlayback() {
        guard isPresented else { return }
        if let player {
            if phase == .playing || phase == .loading {
                player.pause()
                timeoutTask?.cancel(); timeoutTask = nil
                phase = .paused
            } else if phase == .paused {
                phase = .loading
                armTimeout(generation)
                player.play()
            }
        }
        #if os(tvOS)
        if let vlcExcerpt {
            if phase == .paused { vlcExcerpt.play(); phase = .loading; armTimeout(generation) }
            else if phase == .playing { vlcExcerpt.pause(); phase = .paused }
        }
        #endif
        if youtube != nil {
            if phase == .playing || phase == .loading {
                timeoutTask?.cancel(); timeoutTask = nil
                phase = .paused
                webCommand = TrailerWebCommand(action: .pause)
            } else if phase == .paused {
                phase = .loading
                armTimeout(generation)
                webCommand = TrailerWebCommand(action: .play)
            }
        }
    }

    func receive(_ event: TrailerWebEvent, generation token: UUID) {
        guard generation == token, isPresented, youtube != nil,
              phase != .failed, phase != .finished else { return }
        switch event {
        case .ready, .buffering:
            if phase != .paused { phase = .loading; armTimeout(token) }
        case .playing:
            timeoutTask?.cancel(); timeoutTask = nil
            errorMessage = nil
            phase = .playing
        case .paused:
            timeoutTask?.cancel(); timeoutTask = nil
            phase = .paused
        case .ended:
            timeoutTask?.cancel(); timeoutTask = nil
            phase = .finished
        case .blocked:
            timeoutTask?.cancel(); timeoutTask = nil
            phase = .paused
            errorMessage = "Appuyez sur Lecture pour démarrer la bande-annonce."
        case .failed(let message):
            fail(message, token: token)
        }
    }

    func stop() {
        alternateExcerpt = nil
        generation = UUID()
        countdownTask?.cancel(); countdownTask = nil
        timeoutTask?.cancel(); timeoutTask = nil
        releaseNativePlayer()
        #if os(tvOS)
        stopVLCExcerpt()
        #endif
        if youtube != nil { youtube = nil }
        if webCommand != nil { webCommand = nil }
        if countdownStartedAt != nil { countdownStartedAt = nil }
        if errorMessage != nil { errorMessage = nil }
        if isPresented { isPresented = false }
        if phase != .idle { phase = .idle }
    }

    private func startNative(_ url: URL, token: UUID, excerpt: Bool) {
        let item = AVPlayerItem(url: url)
        if excerpt { item.forwardPlaybackEndTime = CMTime(seconds: 30, preferredTimescale: 600) }
        item.preferredForwardBufferDuration = 3
        let candidate = AVPlayer()
        candidate.actionAtItemEnd = .pause
        candidate.automaticallyWaitsToMinimizeStalling = true
        player = candidate
        playerCleanup = { @MainActor [candidate] in
            candidate.pause()
            candidate.replaceCurrentItem(with: nil)
        }
        itemObservation = item.observe(\.status, options: [.new]) { [weak self, weak item] _, _ in
            Task { @MainActor in
                guard let self, let item, self.generation == token,
                      self.player?.currentItem === item else { return }
                if item.status == .failed {
                    #if os(tvOS)
                    if excerpt { self.startVLCExcerpt(url, token: token); return }
                    #endif
                    self.fail("La bande-annonce n’a pas pu être chargée. Vous pouvez revenir au synopsis ou réessayer.", token: token)
                }
            }
        }
        transportObservation = candidate.observe(\.timeControlStatus, options: [.new]) { [weak self, weak candidate] _, _ in
            Task { @MainActor in
                guard let self, let candidate, self.generation == token,
                      self.player === candidate, self.phase != .failed, self.phase != .finished else { return }
                switch candidate.timeControlStatus {
                case .playing:
                    self.timeoutTask?.cancel(); self.timeoutTask = nil
                    self.phase = .playing
                case .waitingToPlayAtSpecifiedRate:
                    self.phase = .loading
                    self.armTimeout(token)
                case .paused:
                    // Initial loading also starts with a paused player.
                    if self.phase == .playing { self.phase = .paused }
                @unknown default: break
                }
            }
        }
        endObserver = NotificationCenter.default.addObserver(forName: .AVPlayerItemDidPlayToEndTime, object: item, queue: .main) { [weak self, weak item] _ in
            Task { @MainActor in
                guard let self, let item, self.generation == token, self.player?.currentItem === item else { return }
                self.timeoutTask?.cancel(); self.timeoutTask = nil
                self.phase = .finished
            }
        }
        failureObserver = NotificationCenter.default.addObserver(forName: .AVPlayerItemFailedToPlayToEndTime, object: item, queue: .main) { [weak self, weak item] _ in
            Task { @MainActor in
                guard let self, let item, self.generation == token, self.player?.currentItem === item else { return }
                self.fail("La lecture de la bande-annonce a été interrompue. Vous pouvez revenir au synopsis ou réessayer.", token: token)
            }
        }
        candidate.replaceCurrentItem(with: item)
        armTimeout(token)
        candidate.play()
    }

    #if os(tvOS)
    // Xtream frequently serves films in Matroska. Reuse the bundled decoder
    // for a bounded preview, wholly independent from watching history.
    private func startVLCExcerpt(_ url: URL, token: UUID) {
        releaseNativePlayer()
        guard let media = VLCMedia(url: url) else { fail("Extrait indisponible.", token: token); return }
        media.addOption(":stop-time=30")
        let decoder = VLCMediaPlayer()
        decoder.media = media
        vlcExcerpt = decoder
        phase = .loading
        timeoutTask?.cancel(); timeoutTask = nil
        armTimeout(token)
        excerptMonitor = Task { @MainActor [weak self, weak decoder] in
            var played = false
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(200))
                guard !Task.isCancelled, let self, self.generation == token, let decoder else { return }
                if decoder.state == .error { self.fail("Le format de cet extrait est illisible.", token: token); return }
                if decoder.isPlaying, self.phase != .paused {
                    played = true
                    self.timeoutTask?.cancel(); self.timeoutTask = nil
                    if self.phase != .playing { self.phase = .playing }
                }
                if played && (decoder.state == .stopped || decoder.time.intValue >= 30_000) {
                    self.stopVLCExcerpt()
                    self.phase = .finished
                    return
                }
            }
        }
    }

    private func stopVLCExcerpt() {
        excerptMonitor?.cancel(); excerptMonitor = nil
        if let vlcExcerpt {
            vlcExcerpt.stop(); vlcExcerpt.drawable = nil
            self.vlcExcerpt = nil
        }
    }
    #endif

    private func armTimeout(_ token: UUID) {
        guard timeoutTask == nil else { return }
        timeoutTask = Task { @MainActor [weak self] in
            do { try await Task.sleep(nanoseconds: 15_000_000_000) }
            catch { return }
            guard let self, !Task.isCancelled, self.generation == token, self.phase == .loading else { return }
            self.timeoutTask = nil
            self.fail("La bande-annonce ne répond pas. Vous pouvez revenir au synopsis ou réessayer.", token: token)
        }
    }

    private func fail(_ message: String, token: UUID) {
        guard generation == token else { return }
        if let alternateExcerpt {
            start(.excerpt(alternateExcerpt))
            return
        }
        timeoutTask?.cancel(); timeoutTask = nil
        releaseNativePlayer()
        #if os(tvOS)
        stopVLCExcerpt()
        #endif
        if youtube != nil { youtube = nil }
        if webCommand != nil { webCommand = nil }
        errorMessage = message
        phase = .failed
    }

    private func releaseNativePlayer() {
        itemObservation?.invalidate(); itemObservation = nil
        transportObservation?.invalidate(); transportObservation = nil
        if let endObserver { NotificationCenter.default.removeObserver(endObserver) }
        if let failureObserver { NotificationCenter.default.removeObserver(failureObserver) }
        endObserver = nil; failureObserver = nil
        let cleanup = playerCleanup
        playerCleanup = nil
        cleanup?()
        if player != nil { player = nil }
    }

    deinit {
        countdownTask?.cancel(); timeoutTask?.cancel()
        itemObservation?.invalidate(); transportObservation?.invalidate()
        if let endObserver { NotificationCenter.default.removeObserver(endObserver) }
        if let failureObserver { NotificationCenter.default.removeObserver(failureObserver) }
        if let cleanup = playerCleanup { Task { @MainActor [cleanup] in cleanup() } }
    }
}
