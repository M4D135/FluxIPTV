import AVFoundation
import Combine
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
    /// The trailer started last, whatever its fiche: what is prepared ahead
    /// waits for its end, as for that of a film.
    private static weak var started: TrailerPreviewController?
    static var isOnScreen: Bool { started.map { $0.phase == .loading || $0.phase == .playing } ?? false }
    /// How long a fiche waits before it plays its trailer by itself: "mets
    /// pas 3s extrait film serie, plutot 5s" (David, 2/12).
    static let countdownDuration: TimeInterval = 5

    /// What is tried when the trailer being opened does not answer. Never the
    /// film: "extrait du film tu demarres le film, c nase" (David, 3/12).
    private var remaining: [TrailerPreviewRoute] = []
    /// The countdown started it: what fails then goes back to the artwork
    /// without a word, nobody having asked for anything.
    private var automatic = false
    private var countdownTask: Task<Void, Never>?
    private var timeoutTask: Task<Void, Never>?
    private var itemObservation: NSKeyValueObservation?
    private var transportObservation: NSKeyValueObservation?
    private var endObserver: NSObjectProtocol?
    private var failureObserver: NSObjectProtocol?
    private var playerCleanup: (@MainActor @Sendable () -> Void)?

    /// Whether a video of YouTube plays inside the application. Every device
    /// does: the Apple TV has no web view and reads the video itself, with the
    /// local package, inside the fiche (lot YT, 12/12 — « je ne veux pas
    /// ouvrir d'appli mais incruster la video youtube comme on fesait au
    /// debut »); Mac and iPhone keep the official IFrame player of the fiche.
    /// The App Store build of the television leaves the local package out
    /// (docs/APP-STORE.md): there, YouTube is never offered.
    static var playsYouTube: Bool {
        #if os(tvOS) && FLUX_APP_STORE
        false
        #else
        true
        #endif
    }

    static func supports(_ route: TrailerPreviewRoute) -> Bool {
        switch route {
        case .native: return true
        case .youtube: return playsYouTube
        default: return false
        }
    }

    func schedule(_ route: TrailerPreviewRoute) {
        guard !Task.isCancelled else { return }
        guard Self.supports(route) else { stop(); return }
        schedule { [route] }
    }

    /// The countdown, then what `current` names when it ends: a trailer
    /// found on line during the countdown is the one that plays.
    func schedule(_ current: @escaping @MainActor () -> [TrailerPreviewRoute]) {
        // A cancelled view task can arrive after the next fiche is visible.
        guard !Task.isCancelled else { return }
        stop()
        let token = generation
        countdownStartedAt = Date()
        phase = .countdown
        countdownTask = Task { @MainActor [weak self] in
            do { try await Task.sleep(nanoseconds: UInt64(Self.countdownDuration * 1_000_000_000)) }
            catch { return }
            guard let self, !Task.isCancelled, self.generation == token else { return }
            let now = current()
            guard now.contains(where: Self.supports) else { self.stop(); return }
            self.start(now, automatic: true)
        }
    }

    /// Any deliberate action cancels the automatic transition. Starting the
    /// video remains possible with the explicit Bande-annonce button.
    func cancelCountdown() {
        guard phase == .countdown else { return }
        stop()
    }

    func start(_ route: TrailerPreviewRoute) { start([route]) }

    /// The first of these this device plays; the others, in their order, when
    /// it does not answer.
    func start(_ routes: [TrailerPreviewRoute], automatic: Bool = false) {
        guard !Task.isCancelled else { return }
        stop()
        let playable = routes.filter(Self.supports)
        guard let route = playable.first else { return }
        remaining = Array(playable.dropFirst())
        self.automatic = automatic
        isPresented = true
        Self.started = self
        open(route)
    }

    private func open(_ route: TrailerPreviewRoute) {
        let token = generation
        #if os(tvOS) && !FLUX_APP_STORE
        // A route that replaces another cancels its resolution (lot YT).
        resolutionTask?.cancel(); resolutionTask = nil
        #endif
        phase = .loading
        switch route {
        case .native(let url):
            startNative(url, token: token)
        case .youtube(let video):
            #if os(tvOS) && !FLUX_APP_STORE
            resolveYouTube(video, token: token)
            #elseif os(tvOS)
            // Never offered there (`supports`): the local package is not in the build.
            _ = video
            fail("Cette bande-annonce ne se lit pas sur cette Apple TV.", token: token)
            #else
            webCommand = TrailerWebCommand(action: .play, generation: token)
            youtube = video
            armTimeout(token)
            #endif
        default: break
        }
    }

    #if os(tvOS) && !FLUX_APP_STORE
    /// The Apple TV reads the YouTube video itself (lot YT, 12/12): the
    /// identifier the route validated is resolved on the device, off the main
    /// thread, 8 s at most; the address that answers goes to the same player
    /// as the native routes. A failure falls to the next route, by the chain
    /// the controller already has; a success is kept a short time, in memory
    /// only. The task is cancelled when the fiche closes or the route changes.
    private var resolutionTask: Task<Void, Never>?

    private func resolveYouTube(_ video: YouTubeTrailer, token: UUID) {
        #if FLUX_CATALOG_UI_TESTING
        // A bench asks nothing of the network (TrailerFinder.enabled): the
        // route is offered, and its resolution fails at once.
        _ = video
        fail(NativeYouTubeTrailerResolver.Failure.network.message, token: token)
        #else
        // 720 on the modest machines (the Apple TV HD), 1080 elsewhere.
        let maximum = FluxGraphics.device.modest ? 720 : 1080
        if let cached = NativeYouTubeTrailerResolver.cachedResolution(video, maximumResolution: maximum) {
            startNative(cached, token: token)
            return
        }
        phase = .loading
        resolutionTask = Task { [weak self] in
            do {
                try Task.checkCancellation()
                let url = try await NativeYouTubeTrailerResolver.resolve(video, maximumResolution: maximum)
                try Task.checkCancellation()
                guard let self, self.generation == token else { return }
                self.resolutionTask = nil
                NativeYouTubeTrailerResolver.rememberResolution(url, of: video, maximumResolution: maximum)
                self.startNative(url, token: token)
            } catch is CancellationError {
                // Only a cancellation by this fiche retires the route silently.
                guard !Task.isCancelled, let self, self.generation == token else { return }
                self.resolutionTask = nil
                self.fail(NativeYouTubeTrailerResolver.Failure.network.message, token: token)
            } catch let failure as NativeYouTubeTrailerResolver.Failure {
                guard let self, self.generation == token else { return }
                self.resolutionTask = nil
                self.fail(failure.message, token: token)
            } catch {
                guard let self, self.generation == token else { return }
                self.resolutionTask = nil
                self.fail(NativeYouTubeTrailerResolver.Failure.invalidResponse.message, token: token)
            }
        }
        #endif
    }
    #endif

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
        if youtube != nil {
            if phase == .playing || phase == .loading {
                timeoutTask?.cancel(); timeoutTask = nil
                phase = .paused
                webCommand = TrailerWebCommand(action: .pause, generation: generation)
            } else if phase == .paused {
                phase = .loading
                armTimeout(generation)
                webCommand = TrailerWebCommand(action: .play, generation: generation)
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
        remaining = []
        automatic = false
        generation = UUID()
        countdownTask?.cancel(); countdownTask = nil
        timeoutTask?.cancel(); timeoutTask = nil
        #if os(tvOS) && !FLUX_APP_STORE
        // Leaving the fiche cancels the resolution under way (lot YT).
        resolutionTask?.cancel(); resolutionTask = nil
        #endif
        releaseNativePlayer()
        if youtube != nil { youtube = nil }
        if webCommand != nil { webCommand = nil }
        if countdownStartedAt != nil { countdownStartedAt = nil }
        if errorMessage != nil { errorMessage = nil }
        if isPresented { isPresented = false }
        if phase != .idle { phase = .idle }
    }

    private func startNative(_ url: URL, token: UUID) {
        let item = AVPlayerItem(url: url)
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
        timeoutTask?.cancel(); timeoutTask = nil
        #if os(tvOS) && !FLUX_APP_STORE
        if let asset = player?.currentItem?.asset as? AVURLAsset {
            NativeYouTubeTrailerResolver.forgetResolution(asset.url)
        }
        #endif
        releaseNativePlayer()
        if youtube != nil { youtube = nil }
        if webCommand != nil { webCommand = nil }
        if !remaining.isEmpty {
            // A late word of the one left behind is not listened to.
            generation = UUID()
            open(remaining.removeFirst())
            return
        }
        if automatic { stop(); return }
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
        #if os(tvOS) && !FLUX_APP_STORE
        resolutionTask?.cancel()
        #endif
        itemObservation?.invalidate(); transportObservation?.invalidate()
        if let endObserver { NotificationCenter.default.removeObserver(endObserver) }
        if let failureObserver { NotificationCenter.default.removeObserver(failureObserver) }
        if let cleanup = playerCleanup { Task { @MainActor [cleanup] in cleanup() } }
    }
}
