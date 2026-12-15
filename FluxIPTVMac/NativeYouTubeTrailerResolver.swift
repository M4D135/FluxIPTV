// Not in the build sent to the App Store: see docs/APP-STORE.md.
#if (os(tvOS) || FLUX_NATIVE_YOUTUBE_TESTING) && !FLUX_APP_STORE
import Foundation
import YouTubeKit

/// Apple TV has no WKWebView. This local, nonofficial resolver accepts only
/// the ID already validated by TrailerPreviewRoute and returns a native URL.
/// It has no account, cookie store, remote instance or browser fallback.
/// The lot YT (12/12) asks it back for the fiche of the Apple TV: the video
/// is read inside the fiche, by the same AVPlayer as the native routes.
enum NativeYouTubeTrailerResolver {
    enum Failure: String, Error, Sendable {
        case restricted, loginRequired, ageRestricted, protectedContent
        case unavailable, unsupported, network, timeout, invalidResponse

        var message: String {
            switch self {
            case .restricted: "Cette bande-annonce ne permet pas la lecture dans l’app."
            case .loginRequired: "YouTube demande une connexion pour cette bande-annonce."
            case .ageRestricted: "Cette bande-annonce demande une vérification d’âge."
            case .protectedContent: "Cette bande-annonce utilise un format protégé."
            case .unavailable: "Cette bande-annonce n’est plus disponible."
            case .unsupported: "Aucun format compatible Apple TV n’est disponible pour cette bande-annonce."
            case .network: "YouTube est inaccessible pour le moment. Réessayez."
            case .timeout: "La bande-annonce met trop de temps à répondre. Réessayez."
            case .invalidResponse: "YouTube ne fournit pas de lecture publique disponible pour cette bande-annonce."
            }
        }
    }

    /// The whole resolution, watch page and player answers included, lasts
    /// 8 s at most (lot YT, 12/12); after that the fiche falls to its next
    /// route by the chain it already has.
    static let deadline: UInt64 = 8_000_000_000

    /// Resolves on the device, off the main thread, 8 s at most. `maximumResolution`
    /// caps the height of the progressive stream (the policy never goes past
    /// 1080; the Apple TV HD asks 720). A successful address is answered once,
    /// here; the cache below keeps it a short time, in memory only.
    static func resolve(_ trailer: YouTubeTrailer, maximumResolution: Int = 1080) async throws -> URL {
        try Task.checkCancellation()
        let identifier = trailer.videoID
        // The parser and its optional JavaScript work stay off MainActor.
        let work = Task.detached(priority: .utility) {
            try await withThrowingTaskGroup(of: URL.self) { group in
                group.addTask {
                    try Task.checkCancellation()
                    var asked = 0
                    while true {
                        asked += 1
                        do {
                            let stream = try await YouTube(videoID: identifier).nativeStream(maximumResolution: maximumResolution)
                            try Task.checkCancellation()
                            guard PublicYouTubePolicy.isMediaURL(stream.url) else { throw PublicYouTubeError.invalidURL }
                            return stream.url
                        } catch PublicYouTubeError.loginRequired where asked == 1 {
                            // YouTube asks a sign-in of a public trailer for one
                            // answer and not the next (about one ask in seven,
                            // Spark and Claude, 12/12): the same public question
                            // is asked once more, inside the same 8 s. No account,
                            // cookie or other client is ever involved.
                            try Task.checkCancellation()
                        }
                    }
                }
                group.addTask {
                    try await Task.sleep(nanoseconds: deadline)
                    throw Failure.timeout
                }
                defer { group.cancelAll() }
                guard let result = try await group.next() else { throw Failure.unavailable }
                return result
            }
        }
        do {
            return try await withTaskCancellationHandler(operation: {
                let url = try await work.value
                try Task.checkCancellation()
                return url
            }, onCancel: { work.cancel() })
        } catch is CancellationError {
            throw CancellationError()
        } catch let error as Failure {
            throw error
        } catch let error as PublicYouTubeError {
            switch error {
            case .restricted: throw Failure.restricted
            case .loginRequired: throw Failure.loginRequired
            case .ageRestricted: throw Failure.ageRestricted
            case .protectedContent: throw Failure.protectedContent
            case .unavailable: throw Failure.unavailable
            case .unsupported, .invalidURL, .invalidIdentifier: throw Failure.unsupported
            case .network: throw Failure.network
            case .timeout: throw Failure.timeout
            case .invalidResponse: throw Failure.invalidResponse
            }
        } catch let error as URLError {
            if Task.isCancelled { throw CancellationError() }
            throw error.code == .timedOut ? Failure.timeout : Failure.network
        } catch {
            if Task.isCancelled { throw CancellationError() }
            throw Failure.invalidResponse
        }
    }

    // MARK: The short memory of successful resolutions

    /// « Une résolution réussie est gardée peu de temps (les adresses expirent)
    /// et seulement en mémoire » (lot YT, 12/12): nothing reaches the disk, and
    /// a fiche reopened quickly does not pay the resolution twice. The keys
    /// carry the height asked, so a modest machine never reads an address
    /// resolved for a taller one.
    @MainActor private static var resolved: [String: (url: URL, asked: Date)] = [:]
    @MainActor private static let resolutionLifetime: TimeInterval = 300
    @MainActor private static let keptResolutions = 12

    @MainActor private static func cacheKey(_ videoID: String, _ maximumResolution: Int) -> String {
        "\(videoID)|\(maximumResolution)"
    }

    @MainActor static func cachedResolution(_ trailer: YouTubeTrailer, maximumResolution: Int) -> URL? {
        guard let entry = resolved[cacheKey(trailer.videoID, maximumResolution)],
              (0..<resolutionLifetime).contains(Date().timeIntervalSince(entry.asked)) else { return nil }
        return entry.url
    }

    @MainActor static func forgetResolution(_ url: URL) {
        // A newer resolution of the same video may already be in use.
        resolved = resolved.filter { $0.value.url != url }
    }

    @MainActor static func rememberResolution(_ url: URL, of trailer: YouTubeTrailer, maximumResolution: Int) {
        resolved[cacheKey(trailer.videoID, maximumResolution)] = (url, Date())
        if resolved.count > keptResolutions {
            let stale = resolved.sorted { $0.value.asked < $1.value.asked }.prefix(resolved.count - keptResolutions)
            for (key, _) in stale { resolved[key] = nil }
        }
    }
}
#endif
