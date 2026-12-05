import Foundation

/// Asks on line what a fiche needs to know about the trailer of its film when
/// the provider gives no stream this device plays: what YouTube says of the
/// video it names, which film it is (Wikidata), whether the iTunes Store of
/// the country of the interface keeps an excerpt of it, and whether the
/// Internet Archive keeps its trailer as a file. "et que les bandes annonces, si pas sur
/// youtube, trouve ailleurs", "si la bande annonce youtube est hs il fallback"
/// (David, 2/12), "dans la langue du logiciel si possible ou l'originale
/// sinon" (3/12), "oui plusieurs fallback si besoin" (4/12). The name, the
/// year and the public number of the film go to wikidata.org and archive.org,
/// the title and the country of the store go to itunes.apple.com, the
/// identifier of a video to youtube.com, and nothing else; Réglages › Apparence turns these questions off. What they
/// answer is kept, so that a film is asked for once, and a film that has no
/// trailer there is not asked for again for days.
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
        var result: TrailerLookup.Result
        var asked: Date
    }

    private let fetch: TrailerLookup.Fetch
    private let lookup: TrailerLookup
    private var entries: [String: Entry] = [:]
    private var videos: [String: (value: YouTubeVideo, asked: Date)] = [:]
    private var loaded = false
    private var saving: Task<Void, Never>?
    private var searches: [String: Task<TrailerLookup.Result?, Never>] = [:]

    private init() {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = 6
        configuration.timeoutIntervalForResource = 10
        configuration.waitsForConnectivity = false
        configuration.httpMaximumConnectionsPerHost = 2
        configuration.httpAdditionalHeaders = ["Accept": "application/json"]
        let session = URLSession(configuration: configuration)
        let fetch: TrailerLookup.Fetch = { url in
            guard let (data, response) = try? await session.data(from: url),
                  let status = (response as? HTTPURLResponse)?.statusCode else { return nil }
            return (status, data)
        }
        self.fetch = fetch
        lookup = TrailerLookup(fetch: fetch)
    }

    /// Follows what becomes known of the trailer of a film: `update` is
    /// called with each better answer, and for the last time when nothing
    /// else is awaited. A question that fails changes nothing.
    func follow(provider: TrailerPreviewRoute, film: TrailerFilm, interfaceLanguage: String, playsYouTube: Bool,
                update: (TrailerPlan) -> Void) async {
        guard Self.enabled else { return }
        // A stream of the provider is never replaced.
        if case .native = provider { return }
        let interface = TrailerLanguages.preferred(interface: interfaceLanguage, device: []).first ?? "en"
        var plan = TrailerPlan(provider: provider)
        async let answer = result(film, interface: interface, playsYouTube: playsYouTube)
        // The video of the provider is asked of YouTube wherever it is named:
        // an Apple TV reads it through its app, the others inside the fiche.
        if case .youtube(let named) = provider, let video = await video(named) {
            plan.providerVideo = video
            guard !Task.isCancelled else { return }
            update(plan)
        }
        guard let result = await answer, !Task.isCancelled else { return }
        plan.originalLanguage = result.originalLanguage
        plan.found = result.found
        update(plan)
    }

    private func video(_ video: YouTubeTrailer) async -> YouTubeVideo? {
        if let known = videos[video.videoID], Date().timeIntervalSince(known.asked) < 6 * 3600 { return known.value }
        guard let answer = await lookup.youtube(video) else { return nil }
        videos[video.videoID] = (answer, Date())
        return answer
    }

    private func result(_ film: TrailerFilm, interface: String, playsYouTube: Bool) async -> TrailerLookup.Result? {
        let key = film.key(interface: interface)
        load()
        if let known = entries[key] {
            // A trailer found is kept a month; a film without one is asked for again after three days.
            let age = Date().timeIntervalSince(known.asked)
            if age >= 0, age < (known.result.found.isEmpty ? 3 : 30) * 86_400 { return known.result }
        }
        if let running = searches[key] { return await running.value }
        let search = Task { [lookup] in await lookup.search(film, interface: interface, playsYouTube: playsYouTube) }
        // The iTunes Store answers beside the archive, so the whole wait stays short.
        let store = Task { await storeTrailer(film, interface: interface) }
        searches[key] = search
        let answered = await search.value
        let excerpt = await store.value
        searches[key] = nil
        // Nothing is remembered of a question the network did not answer.
        guard let answered else {
            return excerpt.isEmpty ? nil : TrailerLookup.Result(found: excerpt)
        }
        let result = TrailerLookup.Result(originalLanguage: answered.originalLanguage, found: excerpt + answered.found)
        entries[key] = Entry(result: result, asked: Date())
        save()
        return result
    }

    /// The excerpt of the iTunes Store of the country of the interface, then of
    /// the US store for the original version (« oui plusieurs fallback si
    /// besoin » (David, 4/12)). Both stores are asked at once, four seconds
    /// per question at most, and nothing is remembered of a question the
    /// network did not answer. Only the title and the country go out.
    private func storeTrailer(_ film: TrailerFilm, interface: String) async -> [TrailerCandidate] {
        let queries = TrailerStoreSearch.queries(for: film)
        guard let first = queries.first else { return [] }
        let country = TrailerStoreSearch.country(interface: interface)
        let original = queries.count > 1 ? queries[1] : first
        // The country of the interface first, the US store for the version of
        // the film beside it; the title without its subtitle, when there is
        // one, is the last attempt.
        async let home = excerpt(first, country, queries: queries, year: film.year)
        async let abroad = original == first && country == "US" ? nil : excerpt(original, "US", queries: queries, year: film.year)
        let homeAnswer = await home
        let abroadAnswer = await abroad
        if let found = homeAnswer ?? abroadAnswer { return [found] }
        guard queries.count > 2 else { return [] }
        let last = queries[2]
        async let retryHome = excerpt(last, country, queries: queries, year: film.year)
        async let retryAbroad = excerpt(last, "US", queries: queries, year: film.year)
        let retryHomeAnswer = await retryHome
        let retryAbroadAnswer = await retryAbroad
        let retryAnswer = retryHomeAnswer ?? retryAbroadAnswer
        return retryAnswer.map { [$0] } ?? []
    }

    private func excerpt(_ term: String, _ country: String, queries: [String], year: Int?) async -> TrailerCandidate? {
        guard let url = TrailerStoreSearch.searchURL(term: term, country: country),
              let answer = await capped(url), answer.status == 200,
              let item = TrailerStoreSearch.excerpt(in: TrailerStoreSearch.items(in: answer.data), titles: queries, year: year)
        else { return nil }
        return TrailerCandidate(stream: item.previewURL, speech: .original)
    }

    /// A short deadline per question: four seconds, then the question is
    /// dropped and the other sources answer for the film.
    private func capped(_ url: URL) async -> (status: Int, data: Data)? {
        await withTaskGroup(of: (status: Int, data: Data)?.self) { group in
            group.addTask { [fetch] in await fetch(url) }
            group.addTask {
                try? await Task.sleep(nanoseconds: 4_000_000_000)
                return nil
            }
            let first = await group.next() ?? nil
            group.cancelAll()
            return first
        }
    }

    // MARK: What was answered, kept with the caches of the application

    private var file: URL? {
        FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first?.appendingPathComponent("trailers-found-v2.json")
    }

    private func load() {
        guard !loaded else { return }
        loaded = true
        guard let file else { return }
        // What an older version kept does not know languages.
        try? FileManager.default.removeItem(at: file.deletingLastPathComponent().appendingPathComponent("trailers-found-v1.json"))
        guard let data = try? Data(contentsOf: file),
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
