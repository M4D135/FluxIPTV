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

    private struct Entry: Codable, Sendable {
        var result: TrailerLookup.Result
        var asked: Date
    }

    private static let limit = 400
    private let lookup: TrailerLookup
    private var entries: [String: Entry] = [:]
    private var videos: [String: (value: YouTubeVideo, asked: Date)] = [:]
    private var loaded = false
    private var loading: Task<[String: Entry], Never>?
    private let writing = DispatchQueue(label: "flux.trailers", qos: .utility)
    private var saving: Task<Void, Never>?
    private let searches = Requests<(result: TrailerLookup.Result, cacheable: Bool)>()
    private let videoChecks = Requests<YouTubeVideo>()

    private init() {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = 6
        configuration.timeoutIntervalForResource = 10
        configuration.waitsForConnectivity = false
        configuration.httpMaximumConnectionsPerHost = 2
        configuration.httpAdditionalHeaders = ["Accept": "application/json"]
        let session = URLSession(configuration: configuration)
        let fetch: TrailerLookup.Fetch = { url in
            await TrailerResponse().read(url, using: session)
        }
        lookup = TrailerLookup(fetch: fetch)
    }

    /// Follows what becomes known of the trailer of a film: `update` is
    /// called with each better answer, and for the last time when nothing
    /// else is awaited. A question that fails changes nothing.
    func follow(provider: TrailerPreviewRoute, film: TrailerFilm, interfaceLanguage: String, playsYouTube: Bool,
                update: (TrailerPlan) -> Void) async {
        guard !Task.isCancelled, Self.enabled else { return }
        // A stream of the provider is never replaced.
        if case .native = provider { return }
        // Series have no other online route in the App Store build.
        if film.series, !playsYouTube { update(TrailerPlan(provider: provider)); return }
        let interface = TrailerLanguages.preferred(interface: interfaceLanguage, device: []).first ?? "en"
        var plan = TrailerPlan(provider: provider)
        // The key of TMDB is read once per search: without it, that source is
        // not asked, and an answer found without it is not kept as one with it.
        let tmdbKey = playsYouTube && film.tmdbID != nil ? TMDBKeyStore.read() : nil
        async let answer = result(film, interface: interface, playsYouTube: playsYouTube, tmdbKey: tmdbKey)
        if playsYouTube, case .youtube(let named) = provider, let video = await video(named) {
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
        if let known = videos[video.videoID], (0..<(6 * 3600.0)).contains(Date().timeIntervalSince(known.asked)) { return known.value }
        return await videoChecks.answer(video.videoID, fetch: { [lookup] in
            await lookup.youtube(video)
        }) { answer in
            guard (answer.title?.utf8.count ?? 0) + (answer.author?.utf8.count ?? 0) <= 8192 else { return }
            videos[video.videoID] = (answer, Date())
            if videos.count > Self.limit, let oldest = videos.min(by: { $0.value.asked < $1.value.asked }) {
                videos[oldest.key] = nil
            }
        }
    }

    private func result(_ film: TrailerFilm, interface: String, playsYouTube: Bool, tmdbKey: String?) async -> TrailerLookup.Result? {
        guard !Task.isCancelled else { return nil }
        // An answer found without the key of TMDB is not kept as one with it:
        // the key only adds a source, it never takes one away.
        var key = film.key(interface: interface) + (playsYouTube ? (tmdbKey == nil ? "" : "|tmdb") : "|native")
        // The original title also guides matching and store searches.
        if let original = film.originalTitle {
            let title = TrailerTitleMatch.comparable(original)
            if !title.isEmpty { key += "|original=" + title }
        }
        await load()
        guard !Task.isCancelled else { return nil }
        if let known = entries[key] {
            // A trailer found is kept a month; a film without one is asked for again after three days.
            let age = Date().timeIntervalSince(known.asked)
            if age >= 0, age < (known.result.found.isEmpty ? 3 : 30) * 86_400 { return known.result }
        }
        let answer = await searches.answer(key, fetch: { [lookup] in
            guard let result = await lookup.search(film, interface: interface, playsYouTube: playsYouTube, tmdbKey: tmdbKey),
                  !Task.isCancelled else { return nil }
            // Keep an oversized reply available to this view only.
            let size = try? JSONEncoder().encode(result).count
            return (result, (size ?? .max) <= 32 * 1024)
        }) { answered in
            guard answered.cacheable, key.utf8.count <= 1024 else { return }
            entries[key] = Entry(result: answered.result, asked: Date())
            if entries.count > Self.limit, let oldest = entries.min(by: { $0.value.asked < $1.value.asked }) {
                entries[oldest.key] = nil
            }
            save()
        }
        return answer?.result
    }

    // Both the film and its provider video can be requested by overlapping views.
    @MainActor private final class Requests<Value: Sendable> {
        private struct Request {
            let task: Task<Value?, Never>
            var followers: Set<UUID> = []
        }
        private var pending: [String: Request] = [:]

        func answer(_ key: String, fetch: @escaping @Sendable () async -> Value?, cache: (Value) -> Void) async -> Value? {
            guard !Task.isCancelled else { return nil }
            let follower = UUID()
            let task = pending[key]?.task ?? Task { await fetch() }
            if pending[key] == nil { pending[key] = Request(task: task) }
            pending[key]?.followers.insert(follower)
            let answer = await withTaskCancellationHandler {
                await task.value
            } onCancel: {
                Task { @MainActor [weak self] in self?.leave(key, follower: follower) }
            }
            guard !Task.isCancelled else { leave(key, follower: follower); return nil }
            if pending[key]?.followers.contains(follower) == true {
                pending[key] = nil
                if let answer { cache(answer) }
            }
            return answer
        }

        private func leave(_ key: String, follower: UUID) {
            guard pending[key]?.followers.remove(follower) != nil, pending[key]?.followers.isEmpty == true else { return }
            pending.removeValue(forKey: key)?.task.cancel()
        }
    }

    // MARK: What was answered, kept with the caches of the application

    private var file: URL? {
        FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first?.appendingPathComponent("trailers-found-v2.json")
    }

    private func load() async {
        guard !loaded else { return }
        guard let file else { return }
        let read = loading ?? Task.detached(priority: .utility) { [limit = Self.limit] () -> [String: Entry] in
            // What an older version kept does not know languages.
            try? FileManager.default.removeItem(at: file.deletingLastPathComponent().appendingPathComponent("trailers-found-v1.json"))
            // Bound older or damaged caches before allocating the decoded entries.
            let maximum = 16 * 1024 * 1024
            guard let size = try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize, (1...maximum).contains(size),
                  let handle = try? FileHandle(forReadingFrom: file) else { return [:] }
            defer { try? handle.close() }
            guard let data = try? handle.read(upToCount: size + 1), data.count == size,
                  let stored = try? JSONDecoder().decode([String: Entry].self, from: data) else { return [:] }
            return stored.count <= limit ? stored : Dictionary(uniqueKeysWithValues:
                stored.sorted { $0.value.asked > $1.value.asked }.prefix(limit).map { ($0.key, $0.value) })
        }
        loading = read
        let stored = await read.value
        // Another fiche may have installed the snapshot and added answers.
        guard !loaded else { return }
        entries = stored
        loaded = true
        loading = nil
    }

    private func save() {
        saving?.cancel()
        saving = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 2_000_000_000)
            guard !Task.isCancelled, let self, let file = self.file else { return }
            let snapshot = self.entries
            self.writing.async {
                guard let data = try? JSONEncoder().encode(snapshot) else { return }
                try? data.write(to: file, options: .atomic)
            }
        }
    }
}

/// One metadata request on the shared session. A redirect can return the
/// media itself, and a compressed body can outgrow its declared length.
private final class TrailerResponse: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    private typealias Answer = (status: Int, data: Data)
    private static let limit = 8 * 1024 * 1024
    private let lock = NSLock()
    private var request: URLSessionDataTask?
    private var completion: CheckedContinuation<Answer?, Never>?
    // Only the serial delegate queue touches the response.
    private var status: Int?
    private var body = Data()

    func read(_ url: URL, using session: URLSession) async -> (status: Int, data: Data)? {
        await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                lock.lock()
                guard !Task.isCancelled else { lock.unlock(); continuation.resume(returning: nil); return }
                let task = session.dataTask(with: url)
                task.delegate = self
                request = task
                completion = continuation
                lock.unlock()
                task.resume()
            }
        } onCancel: {
            self.lock.lock()
            let task = self.request
            self.lock.unlock()
            task?.cancel()
        }
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard let http = response as? HTTPURLResponse, http.expectedContentLength <= Int64(Self.limit) else {
            status = nil
            completionHandler(.cancel)
            return
        }
        status = http.statusCode
        completionHandler(.allow)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard status != nil else { return }
        guard data.count <= Self.limit - body.count else {
            status = nil
            body = Data()
            dataTask.cancel()
            return
        }
        body.append(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        lock.lock()
        let continuation = completion
        completion = nil
        request = nil
        lock.unlock()
        continuation?.resume(returning: error == nil ? status.map { ($0, body) } : nil)
    }
}
