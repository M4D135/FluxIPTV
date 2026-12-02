import Foundation

/// Asks on line what a fiche needs to know about the trailer of its film
/// when the provider gives no stream this device plays: whether the video of
/// YouTube it names is still there, and whether the Internet Archive keeps
/// the trailer as a file. "et que les bandes annonces, si pas sur youtube,
/// trouve ailleurs", "si la bande annonce youtube est hs il fallback" (David,
/// 2/12). The name and the year of the film go to archive.org, the identifier
/// of the video to youtube.com, and nothing else; Réglages › Apparence turns
/// both questions off. What they answer is kept, so that a film is asked for
/// once, and a film that has no trailer there is not asked for again for days.
@MainActor final class TrailerFinder {
    static let shared = TrailerFinder()
    /// On until the user says otherwise.
    static let enabledKey = "fluxiptv.trailers.online.v1"
    static var enabled: Bool {
        #if FLUX_CATALOG_UI_TESTING
        // A bench asks nothing of the network: its titles are its own.
        false
        #else
        UserDefaults.standard.object(forKey: enabledKey) as? Bool ?? true
        #endif
    }

    private struct Entry: Codable {
        var stream: String?
        var language: String?
        var asked: Date
    }

    private let session: URLSession
    private var entries: [String: Entry] = [:]
    private var gone: [String: (value: Bool, asked: Date)] = [:]
    private var loaded = false
    private var saving: Task<Void, Never>?
    private var searches: [String: Task<Entry?, Never>] = [:]

    private init() {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = 6
        configuration.timeoutIntervalForResource = 10
        configuration.waitsForConnectivity = false
        configuration.httpMaximumConnectionsPerHost = 2
        configuration.httpAdditionalHeaders = ["Accept": "application/json"]
        session = URLSession(configuration: configuration)
    }

    /// What is known of the trailer of a film, from what the provider names.
    /// Never slower than the two questions it may ask, which stop after six
    /// seconds; a question that fails changes nothing.
    func plan(provider: TrailerPreviewRoute, title: String, year: Int?, excerpt: URL?, interfaceLanguage: String) async -> TrailerPlan {
        var plan = TrailerPlan(provider: provider, excerpt: excerpt)
        guard Self.enabled else { return plan }
        if case .native = provider { return plan }
        let languages = TrailerLanguages.preferred(interface: interfaceLanguage, device: Locale.preferredLanguages)
        async let entry = archived(title: title, year: year, languages: languages)
        if case .youtube(let video) = provider { plan.providerGone = await isGone(video) }
        if let entry = await entry, let text = entry.stream, let url = URL(string: text), case .native = TrailerPreviewRoute.resolve(url) {
            plan.found = url
            plan.foundInInterfaceLanguage = entry.language != nil && entry.language == languages.first
        }
        return plan
    }

    // MARK: YouTube

    private func isGone(_ video: YouTubeTrailer) async -> Bool {
        if let known = gone[video.videoID], Date().timeIntervalSince(known.asked) < 6 * 3600 { return known.value }
        var request = URLRequest(url: YouTubeAvailability.checkURL(for: video))
        request.httpMethod = "GET"
        guard let (_, response) = try? await session.data(for: request), let http = response as? HTTPURLResponse else { return false }
        let state = YouTubeAvailability.read(status: http.statusCode)
        guard state != .unknown else { return false }
        gone[video.videoID] = (state == .unavailable, Date())
        return state == .unavailable
    }

    // MARK: Internet Archive

    private func archived(title: String, year: Int?, languages: [String]) async -> Entry? {
        let words = TrailerTitleMatch.nameWords(ofCatalogueName: title)
        guard !words.isEmpty else { return nil }
        let key = words.joined(separator: " ") + "|" + (year.map(String.init) ?? "") + "|" + (languages.first ?? "")
        load()
        if let known = entries[key] {
            // A trailer found is kept a month; a film without one is asked for again after three days.
            let age = Date().timeIntervalSince(known.asked)
            if age < (known.stream == nil ? 3 : 30) * 86_400 { return known }
        }
        if let running = searches[key] { return await running.value }
        let search = Task<Entry?, Never> { [session] in
            guard let question = ArchiveTrailers.searchURL(title: title),
                  let (answer, response) = try? await session.data(from: question),
                  (response as? HTTPURLResponse)?.statusCode == 200 else { return nil }
            let candidates = ArchiveTrailers.candidates(in: answer)
            guard let chosen = ArchiveTrailers.choose(candidates, title: title, year: year, languages: languages),
                  let files = ArchiveTrailers.filesURL(for: chosen),
                  let (list, listed) = try? await session.data(from: files),
                  (listed as? HTTPURLResponse)?.statusCode == 200 else {
                return Entry(stream: nil, language: nil, asked: Date())
            }
            let stream = ArchiveTrailers.stream(in: list, identifier: chosen.identifier)
            return Entry(stream: stream?.absoluteString, language: chosen.language, asked: Date())
        }
        searches[key] = search
        let entry = await search.value
        searches[key] = nil
        // Nothing is remembered of a question the network did not answer.
        if let entry {
            entries[key] = entry
            save()
        }
        return entry
    }

    // MARK: What was answered, kept with the caches of the application

    private var file: URL? {
        FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first?.appendingPathComponent("trailers-found-v1.json")
    }

    private func load() {
        guard !loaded else { return }
        loaded = true
        guard let file, let data = try? Data(contentsOf: file),
              let stored = try? JSONDecoder().decode([String: Entry].self, from: data) else { return }
        entries = stored
    }

    private func save() {
        saving?.cancel()
        saving = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 2_000_000_000)
            guard !Task.isCancelled, let self, let file = self.file else { return }
            // The four hundred most recent answers are enough.
            let kept = self.entries.sorted { $0.value.asked > $1.value.asked }.prefix(400)
            let snapshot = Dictionary(uniqueKeysWithValues: kept.map { ($0.key, $0.value) })
            Task.detached(priority: .utility) {
                guard let data = try? JSONEncoder().encode(snapshot) else { return }
                try? data.write(to: file, options: .atomic)
            }
        }
    }
}
