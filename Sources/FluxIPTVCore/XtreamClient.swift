import Foundation
import CoreFoundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// Small client for the conventional Xtream-compatible Player API.
/// The service is supplied by the user; no provider is bundled with this app.
public struct XtreamClient: Sendable {
    private let session: URLSession

    public init(session: URLSession = .shared) {
        self.session = session
    }

    public func fetchCatalog(
        server: URL, username: String, password: String, sourceID: UUID
    ) async throws -> [IPTVItem] {
        try await fetchCatalogSections(server: server, username: username, password: password, sourceID: sourceID).items
    }

    public struct CatalogResponse: Sendable {
        public var items: [IPTVItem]
        public var unavailable: [IPTVMediaKind]
        public var guideURL: URL? = nil
        /// What the account said of its subscription when the list was read.
        public var subscription: IPTVSubscription? = nil
    }

    /// What is being read of a catalogue, for whoever shows how far its load is.
    public enum CatalogProgress: Equatable, Sendable {
        case started(IPTVMediaKind)
        /// `count` is nil when the provider did not give the section.
        case ended(IPTVMediaKind, count: Int?)
    }

    /// `progress` is told when each section starts and ends, as they are read
    /// on this device: one after the other on a television, all together elsewhere.
    public func fetchCatalogSections(
        server: URL, username: String, password: String, sourceID: UUID,
        progress: (@Sendable (CatalogProgress) async -> Void)? = nil
    ) async throws -> CatalogResponse {
        try Task.checkCancellation()
        // The account is verified for the first section: something moves at once.
        #if os(tvOS)
        await progress?(.started(.live))
        #else
        for kind in IPTVMediaKind.allCases { await progress?(.started(kind)) }
        #endif
        let auth = try await request(server: server, username: username, password: password, action: nil)
        guard let user = auth as? [String: Any],
              let info = user["user_info"] as? [String: Any] else {
            throw IPTVError.invalidResponse
        }
        let ended = Self.ended(info)
        guard Self.string(info["auth"]) == "1" else { throw ended ?? IPTVError.authenticationFailed }
        let subscription = Self.subscription(info)
        let archiveTimeZone = (user["server_info"] as? [String: Any])?["timezone"] as? String

        @Sendable func load(_ kind: IPTVMediaKind) async -> Result<[IPTVItem], Error> {
            let actions: (String, String)
            switch kind {
            case .live: actions = ("get_live_streams", "get_live_categories")
            case .movie: actions = ("get_vod_streams", "get_vod_categories")
            case .series: actions = ("get_series", "get_series_categories")
            }
            let items = await section(server: server, username: username, password: password, streams: actions.0,
                                      categories: actions.1, sourceID: sourceID, kind: kind, archiveTimeZone: archiveTimeZone)
            // A section given up is not one the provider failed to give.
            if !Task.isCancelled { await progress?(.ended(kind, count: (try? items.get())?.count)) }
            return items
        }
        #if os(tvOS)
        // Keep only one large JSON response in memory while decoding it on the television.
        var parts: [Result<[IPTVItem], Error>] = []
        for kind in IPTVMediaKind.allCases {
            try Task.checkCancellation()
            // The live step already started with the account check.
            if kind != .live { await progress?(.started(kind)) }
            parts.append(await load(kind))
        }
        #else
        async let live = load(.live)
        async let films = load(.movie)
        async let shows = load(.series)
        let parts = await [live, films, shows]
        #endif
        try Task.checkCancellation()
        var result = CatalogResponse(items: [], unavailable: [])
        result.subscription = subscription
        result.items.reserveCapacity(parts.reduce(0) { $0 + ((try? $1.get())?.count ?? 0) })
        var failure: Error?
        for (kind, part) in zip(IPTVMediaKind.allCases, parts) {
            switch part {
            case .success(let items): result.items += items
            case .failure(let error): result.unavailable.append(kind); failure = failure ?? error
            }
        }
        // Nothing came: the reason is the end of the subscription when the
        // account tells it, else the one of the first section, a connection
        // lost in the middle being no answer that was not understood.
        if result.items.isEmpty { throw ended ?? failure ?? IPTVError.emptyCatalog }
        return result
    }

    public func connectionUsage(server: URL, username: String, password: String) async throws -> String? {
        let response = try await request(server: server, username: username, password: password, action: nil)
        guard let root = response as? [String: Any], let info = root["user_info"] as? [String: Any] else { return nil }
        if let ended = Self.ended(info) { return ended.errorDescription }
        if Self.string(info["auth"]) == "0" { return "Le fournisseur a refusé l’authentification de la liste." }
        guard Self.string(info["auth"]) == "1", let active = Int(Self.string(info["active_cons"]) ?? ""),
              let maximum = Int(Self.string(info["max_connections"]) ?? ""), maximum > 0, active >= 0 else { return nil }
        let count = active <= 1 ? "\(active) connexion utilisée" : "\(active) connexions utilisées"
        return "L’abonnement indique \(count) sur \(maximum)."
    }

    /// An account that its provider closed says it, and still opens.
    private static func ended(_ info: [String: Any]) -> IPTVError? {
        switch string(info["status"])?.lowercased() {
        case "expired": return .subscriptionExpired
        case "disabled", "banned": return .subscriptionDisabled
        default: return nil
        }
    }

    private func section(server: URL, username: String, password: String, streams: String, categories: String,
                         sourceID: UUID, kind: IPTVMediaKind, archiveTimeZone: String?) async -> Result<[IPTVItem], Error> {
        async let groups = try? request(server: server, username: username, password: password, action: categories)
        for attempt in 0...1 {
            do {
                try Task.checkCancellation()
                let response = try await request(server: server, username: username, password: password, action: streams)
                guard let rows = Self.catalogRows(response) else { throw IPTVError.invalidResponse }
                let names = await groups.flatMap(Self.catalogRows) ?? []
                try Task.checkCancellation()
                let items = Self.decodeItems(rows, categories: names, sourceID: sourceID, kind: kind, archiveTimeZone: archiveTimeZone)
                try Task.checkCancellation()
                // Only an explicit empty list may clear a previously loaded section.
                guard rows.isEmpty || !items.isEmpty else { throw IPTVError.invalidResponse }
                return .success(items)
            } catch {
                if Task.isCancelled || attempt == 1 { return .failure(error) }
                // Asked too often, it answers a little later.
                let busy = (error as? IPTVError)?.asksToWait == true
                if !busy, let error = error as? IPTVError, case .serverError(let status) = error,
                   status < 500 && status != 408 { return .failure(error) }
                try? await Task.sleep(nanoseconds: busy ? 3_000_000_000 : 500_000_000)
            }
        }
        return .failure(IPTVError.invalidResponse)
    }

    /// The entries of a list: one that is empty or broken among them is left
    /// out, and no longer takes the whole section with it.
    static func rows(_ response: Any?) -> [[String: Any]]? {
        if let rows = response as? [[String: Any]] { return rows }
        guard let list = response as? [Any] else { return nil }
        let kept = list.compactMap { $0 as? [String: Any] }
        return kept.isEmpty && !list.isEmpty ? nil : kept
    }

    static func catalogRows(_ response: Any) -> [[String: Any]]? {
        if let rows = rows(response) { return rows }
        guard let object = response as? [String: Any], object["error"] == nil, object["message"] == nil,
              object["code"] == nil || string(object["code"]) == "0" else { return nil }
        for key in ["data", "streams", "series", "categories"] {
            if let rows = rows(object[key]) { return rows }
        }
        return indexedRows(object)
    }

    /// Some providers send an array as an object keyed by decimal positions.
    static func indexedRows(_ object: [String: Any]) -> [[String: Any]]? {
        guard !object.isEmpty else { return nil }
        var keys: [(number: Int, key: String)] = []
        keys.reserveCapacity(object.count)
        for key in object.keys {
            guard let number = Int(key) else { return nil }
            keys.append((number, key))
        }
        // Parse each key once. Resolve "01" and "1" independently of hash order.
        keys.sort { $0.number != $1.number ? $0.number < $1.number : $0.key < $1.key }
        let rows = keys.compactMap { object[$0.key] as? [String: Any] }
        return rows.isEmpty ? nil : rows
    }

    public func fetchSeasons(server: URL, username: String, password: String, series: IPTVItem) async throws -> [IPTVSeason] {
        guard series.isSeriesCollection, let seriesID = series.xtreamStreamID else { throw IPTVError.invalidResponse }
        let response = try await request(server: server, username: username, password: password,
                                         action: "get_series_info", parameters: [URLQueryItem(name: "series_id", value: seriesID)])
        guard let response = response as? [String: Any], response["episodes"] != nil else { throw IPTVError.invalidResponse }
        return Self.decodeSeasons(response, series: series)
    }

    /// A provider tells the episodes of a series with its details: both from one answer. The
    /// episodes are empty when the answer gives none.
    public func fetchSeries(server: URL, username: String, password: String, series: IPTVItem) async throws -> (info: IPTVTitleInfo, seasons: [IPTVSeason]) {
        let object = try await titleAnswer(server: server, username: username, password: password, item: series)
        return (Self.titleInfo(object, item: series), object["episodes"] == nil ? [] : Self.decodeSeasons(object, series: series))
    }

    public func fetchDetails(server: URL, username: String, password: String, item: IPTVItem) async throws -> IPTVDetails {
        try await fetchTitleInfo(server: server, username: username, password: password, item: item).details
    }

    /// The details of a film or a series and its wide picture, asked of the
    /// source for that title alone.
    public func fetchTitleInfo(server: URL, username: String, password: String, item: IPTVItem) async throws -> IPTVTitleInfo {
        guard item.xtreamStreamID != nil, item.kind == .movie || item.isSeriesCollection else { return IPTVTitleInfo(item: item) }
        return Self.titleInfo(try await titleAnswer(server: server, username: username, password: password, item: item), item: item)
    }

    private func titleAnswer(server: URL, username: String, password: String, item: IPTVItem) async throws -> [String: Any] {
        guard let id = item.xtreamStreamID, item.kind == .movie || item.isSeriesCollection else { throw IPTVError.invalidResponse }
        let response = try await request(server: server, username: username, password: password, action: item.isSeriesCollection ? "get_series_info" : "get_vod_info", parameters: [URLQueryItem(name: item.isSeriesCollection ? "series_id" : "vod_id", value: id)])
        // An error is no fiche: kept as one, the title stayed without its
        // details until the list was read again.
        guard let object = response as? [String: Any], object["error"] == nil,
              object["user_info"] == nil || object["info"] != nil else { throw IPTVError.invalidResponse }
        // HTTP 200 can carry only a status or a message. Keep partial fiches.
        let hasInfo = (object["info"] as? [String: Any])?.isEmpty == false
        let hasMovie = (object["movie_data"] as? [String: Any])?.isEmpty == false
        let hasEpisodes = item.isSeriesCollection && (object["episodes"] is [Any] || object["episodes"] is [String: Any])
        guard hasInfo || hasMovie || hasEpisodes || !Self.credits(object).isEmpty else { throw IPTVError.invalidResponse }
        return object
    }

    /// Programme schedule for a single live channel: asks for the full channel
    /// table (`get_simple_data_table`) first, and falls back to the short schedule
    /// (`get_short_epg`) when the first call is refused, invalid, or empty.
    public func fetchChannelProgrammes(
        server: URL, username: String, password: String,
        streamID: String, channelID: String, shortLimit: Int = XtreamGuide.defaultShortLimit,
        timeZoneID: String? = nil
    ) async throws -> [EPGProgramme] {
        // A date without its seconds since 1970 is at the hour of the provider.
        let zone = timeZoneID.flatMap(TimeZone.init(identifier:)) ?? XtreamGuide.utcTimeZone
        let trimmedStream = streamID.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedStream.isEmpty else { return [] }
        var tableSucceededEmpty = false
        do {
            try Task.checkCancellation()
            let table = try await request(
                server: server, username: username, password: password,
                action: "get_simple_data_table",
                parameters: [URLQueryItem(name: "stream_id", value: trimmedStream)]
            )
            guard XtreamGuide.isValidResponse(table) else { throw IPTVError.invalidResponse }
            let programmes = XtreamGuide.parse(table, channelID: channelID, fallbackTimeZone: zone)
            if !programmes.isEmpty { return programmes }
            tableSucceededEmpty = true
        } catch is CancellationError {
            throw CancellationError()
        } catch {
            if Task.isCancelled { throw CancellationError() }
            // Asked too often: a second question at once is one more.
            if (error as? IPTVError)?.asksToWait == true { throw error }
        }
        try Task.checkCancellation()
        do {
            let short = try await request(
                server: server, username: username, password: password,
                action: "get_short_epg",
                parameters: [
                    URLQueryItem(name: "stream_id", value: trimmedStream),
                    URLQueryItem(name: "limit", value: String(max(1, shortLimit)))
                ]
            )
            guard XtreamGuide.isValidResponse(short) else { throw IPTVError.invalidResponse }
            return XtreamGuide.parse(short, channelID: channelID, fallbackTimeZone: zone)
        } catch is CancellationError {
            throw CancellationError()
        } catch {
            if Task.isCancelled { throw CancellationError() }
            // A channel without programmes is remembered for half an hour: not
            // one whose second question was cut off.
            if tableSucceededEmpty, !(error is URLError), (error as? IPTVError)?.asksToWait != true { return [] }
            throw error
        }
    }

    /// The answer about one title: what it says first, then what the list
    /// said of it. The picture of a film comes from here; a list of films
    /// seldom gives one.
    static func titleInfo(_ object: [String: Any], item: IPTVItem) -> IPTVTitleInfo {
        let info = object["info"] as? [String:Any] ?? [:]
        let data = object["movie_data"] as? [String:Any] ?? [:]
        let details = Self.details(info).fillingMissing(from: Self.details(data)).fillingMissing(from: item.details)
        let backdrop = Self.backdrop(info["backdrop_path"]) ?? Self.backdrop(info["backdrop"]) ?? item.backdropURL
        let credits = Self.credits(info).fillingMissing(from: Self.credits(data)).fillingMissing(from: Self.credits(object))
        var result = IPTVTitleInfo(details: details, backdropURL: backdrop, credits: credits)
        // What the provider adds of the title asked about alone: the picture and
        // the sound of its stream, its country, the day it came out.
        let technical = TitleFacts.technical(video: info["video"], audio: info["audio"])
        if !technical.isEmpty { result.technical = technical }
        result.country = Self.fact(info["country"]) ?? Self.fact(data["country"])
        result.released = ["releasedate", "release_date", "releaseDate", "air_date"].lazy.compactMap { TitleFacts.day(info[$0]) }.first
        if item.kind == .movie {
            result.playbackExtension = sanitizedExtension(data["container_extension"] as? String)
            result.directMediaURL = mediaURL(data["direct_source"])
        }
        return result
    }

    static func details(_ info: [String:Any]) -> IPTVDetails {
        func value(_ keys: String...) -> String? {
            for key in keys {
                if let text = string(info[key])?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty, !isNull(text) {
                    return native(capped(text))
                }
            }
            return nil
        }
        // URLs must not use the synopsis text cap: cutting a signed address
        // silently changes its signature. Native media wins even if an earlier
        // field contains a valid YouTube ID.
        let candidates = ["trailer_url", "youtube_trailer", "trailer"].compactMap { key -> URL? in
            guard let raw = string(info[key])?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !raw.isEmpty, !isNull(raw) else { return nil }
            if let youtube = YouTubeTrailer(videoID: raw) { return youtube.watchURL }
            guard let url = try? IPTVURL.validated(raw) else { return nil }
            // A YouTube channel/search page or invalid ID is not a trailer.
            if YouTubeTrailer.isYouTubeHost(url.host ?? ""), YouTubeTrailer(url: url) == nil { return nil }
            return url
        }
        let trailer = TrailerPreviewRoute.preferredURL(from: candidates)
        // A rating out of ten; some providers give it out of five only, which
        // the screens and the groups of the ratings double, as the page does.
        func rating() -> String? {
            if let given = value("rating"), CatalogGrouping.ratingTenths(given) != nil { return given }
            if let five = value("rating_5based").flatMap({ Double($0.replacingOccurrences(of: ",", with: ".")) }), five > 0, five <= 5 {
                return String(format: "%.1f", five * 2)
            }
            return value("rating")
        }
        return IPTVDetails(synopsis: value("plot","description","overview"), year: value("year","releaseDate","release_date","releasedate","air_date"), duration: value("duration","episode_run_time"), rating: rating(), genre: value("genre"), cast: value("cast","actors"), director: value("director","directors"), trailerURL: trailer,
                           originalTitle: value("o_name","original_name","original_title"), tmdbID: value("tmdb_id","tmdb").flatMap(Self.filmNumber))
    }

    /// The number of a film, when it is one: some providers write 0.
    private static func filmNumber(_ text: String) -> String? {
        guard (1...9).contains(text.utf8.count), text.utf8.allSatisfy({ (48...57).contains($0) }), Int(text) != 0 else { return nil }
        return text
    }

    /// Accept credits actually embedded in the provider response. A relative
    /// profile_path is not enough to identify an image server, so it remains
    /// absent rather than being rewritten into a guessed third-party URL.
    static func credits(_ info: [String: Any]) -> IPTVTitleCredits {
        let nested = info["credits"] as? [String: Any] ?? [:]
        let cast = people(nested["cast"], roleKeys: ["character", "role"])
            + people(info["cast"], roleKeys: ["character", "role"])
            + people(info["actors"], roleKeys: ["character", "role"])
        var directors = people(nested["directors"], roleKeys: ["job", "role"])
            + people(info["directors"], roleKeys: ["job", "role"])
            + people(info["director"], roleKeys: ["job", "role"])
        var producers = people(nested["producers"], roleKeys: ["job", "role"])
            + people(info["producers"], roleKeys: ["job", "role"])
            + people(info["producer"], roleKeys: ["job", "role"])
        for entry in (rows(nested["crew"]) ?? []) + (rows(info["crew"]) ?? []) {
            guard let job = creditText(entry["job"]) else { continue }
            let normalized = job.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: Locale(identifier: "en_US_POSIX"))
            let credit = people(entry, roleKeys: ["job", "role"])
            if ["director", "realisation", "realisateur", "realisatrice"].contains(normalized) {
                directors += credit
            } else if ["producer", "executive producer", "co-producer", "associate producer", "co-executive producer", "line producer", "supervising producer", "producteur", "productrice", "producteur executif", "productrice executive"].contains(normalized) {
                producers += credit
            }
        }
        return IPTVTitleCredits(cast: cast, directors: directors, producers: producers)
    }

    private static func people(_ raw: Any?, roleKeys: [String]) -> [IPTVPersonCredit] {
        if let entries = raw as? [Any] {
            return entries.flatMap { people($0, roleKeys: roleKeys) }
        }
        if let entry = raw as? [String: Any] {
            guard let name = creditText(entry["name"]) ?? creditText(entry["original_name"]) else { return [] }
            let role = roleKeys.lazy.compactMap { creditText(entry[$0]) }.first
            let portrait = ["portrait_url", "profile_url", "profile_path", "photo_url", "image_url", "portrait", "photo", "image", "picture"]
                .lazy.compactMap { key -> URL? in
                    guard let raw = entry[key] as? String else { return nil }
                    return IPTVURL.remoteImage(raw)
                }.first
            return [IPTVPersonCredit(name: name, role: role, portraitURL: portrait)]
        }
        guard let text = creditText(raw) else { return [] }
        return TitleFacts.people(text, limit: Int.max).map { IPTVPersonCredit(name: $0) }
    }

    private static func creditText(_ raw: Any?) -> String? {
        guard let raw = raw as? String else { return nil }
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, text != "0", !isNull(text) else { return nil }
        return native(capped(text))
    }

    private func request(server: URL, username: String, password: String, action: String?, parameters: [URLQueryItem] = []) async throws -> Any {
        try Task.checkCancellation()
        guard let scheme = server.scheme?.lowercased(), (scheme == "http" || scheme == "https"),
              server.host != nil else { throw IPTVError.invalidURL }
        var components = URLComponents(url: server, resolvingAgainstBaseURL: false)
        let path = (components?.path ?? "").trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        components?.path = "/" + (path.hasSuffix("player_api.php") ? path :
            (path.isEmpty ? "player_api.php" : path + "/player_api.php"))
        components?.queryItems = [
            URLQueryItem(name: "username", value: username),
            URLQueryItem(name: "password", value: password)
        ] + (action.map { [URLQueryItem(name: "action", value: $0)] } ?? []) + parameters
        // PHP query parsing treats a bare plus as a space; preserve literal plus signs.
        if let query = components?.percentEncodedQuery {
            components?.percentEncodedQuery = query.replacingOccurrences(of: "+", with: "%2B")
        }
        guard let url = components?.url else { throw IPTVError.invalidURL }
        var request = URLRequest(url: url)
        request.timeoutInterval = 30
        request.cachePolicy = .reloadIgnoringLocalCacheData
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        #if canImport(FoundationNetworking)
        let (data, response) = try await cancellableData(for: request)
        #else
        let (data, response) = try await session.data(for: request)
        #endif
        guard let http = response as? HTTPURLResponse else { throw IPTVError.invalidResponse }
        if action == nil && (http.statusCode == 401 || http.statusCode == 403) { throw IPTVError.authenticationFailed }
        guard (200...299).contains(http.statusCode) else { throw IPTVError.serverError(http.statusCode) }
        try Task.checkCancellation()
        guard let json = try? JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed]) else {
            throw IPTVError.invalidResponse
        }
        try Task.checkCancellation()
        return json
    }

    #if canImport(FoundationNetworking)
    /// Swift 6.2's FoundationNetworking synchronously cancels a data task while Swift
    /// holds its cancellation lock. A simultaneous reply can wait on that same lock
    /// (swift-corelibs-foundation #5412). Cancel the original task off the handler.
    private func cancellableData(for request: URLRequest) async throws -> (Data, URLResponse) {
        try Task.checkCancellation()
        let replies = AsyncThrowingStream<(Data, URLResponse), Error> { reply in
            let task = session.dataTask(with: request) { data, response, error in
                if let error {
                    reply.finish(throwing: error)
                } else if let data, let response {
                    reply.yield((data, response))
                    reply.finish()
                } else {
                    reply.finish(throwing: URLError(.badServerResponse))
                }
            }
            reply.onTermination = { reason in
                if case .cancelled = reason {
                    DispatchQueue.global().async { task.cancel() }
                }
            }
            task.resume()
        }
        var iterator = replies.makeAsyncIterator()
        guard let response = try await iterator.next() else { throw CancellationError() }
        return response
    }
    #endif

    static func decodeItems(
        _ object: Any, categories: Any, sourceID: UUID, kind: IPTVMediaKind, archiveTimeZone: String? = nil
    ) -> [IPTVItem] {
        guard !Task.isCancelled, let streams = object as? [[String: Any]] else { return [] }
        var labels: [String: String] = [:]
        for category in (categories as? [[String: Any]]) ?? [] {
            guard let id = string(category["category_id"]),
                  let title = category["category_name"] as? String else { continue }
            labels[id] = native(title)
        }
        var seen = Set<String>()
        let idPrefix = "\(sourceID.uuidString):\(kind.rawValue):"
        var items: [IPTVItem] = []
        items.reserveCapacity(min(streams.count, 100_000))
        for (index, stream) in streams.enumerated() {
            if index.isMultiple(of: 256), Task.isCancelled { return [] }
            guard let streamID = identifier(stream[kind == .series ? "series_id" : "stream_id"]) else { continue }
            let title = (stream["name"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines)
            guard let title, !title.isEmpty, seen.insert(streamID).inserted else { continue }
            let category = string(stream["category_id"]).flatMap { labels[$0] } ?? "Sans catégorie"
            let fileExtension: String? = kind == .movie ? sanitizedExtension(stream["container_extension"] as? String) : nil
            items.append(IPTVItem(
                id: idPrefix + streamID,
                sourceID: sourceID,
                name: native(title),
                group: category,
                logoURL: IPTVURL.remoteImage(stream["stream_icon"] as? String) ?? IPTVURL.remoteImage(stream["cover"] as? String),
                kind: kind,
                directURL: kind == .series ? nil : mediaURL(stream["direct_source"]),
                xtreamStreamID: streamID,
                fileExtension: fileExtension, isSeriesCollection: kind == .series,
                backdropURL: Self.backdrop(stream["backdrop_path"]) ?? Self.backdrop(stream["backdrop"]), details: Self.details(stream),
                epgChannelID: Self.string(stream["epg_channel_id"]),
                channelNumber: kind == .live ? Self.string(stream["num"]).flatMap { Int($0) } : nil,
                catchupDays: kind == .live && Self.string(stream["tv_archive"]) == "1"
                    ? Self.string(stream["tv_archive_duration"]).flatMap { Int($0) } : nil,
                addedOn: Self.addedDay(stream["added"]) ?? Self.addedDay(stream["last_modified"]),
                catchup: kind == .live && Self.string(stream["tv_archive"]) == "1"
                    ? Self.string(stream["tv_archive_duration"]).flatMap { Int($0) }.flatMap { $0 > 0 ? IPTVCatchup(kind: .xtream, days: $0, timeZoneID: archiveTimeZone) : nil } : nil
            ))
        }
        return Task.isCancelled ? [] : items
    }

    /// The day a provider dates a title with «added» or «last_modified»,
    /// counted from the first of January 2000. The page keeps the same two
    /// fields and the same threshold (web/catalogue.mjs, David, 10/12:
    /// « recupere le max d'informations depuis le flux iptv »). A small
    /// integer, as the channel number and the catchup days are (lot C).
    static func addedDay(_ value: Any?) -> Int? {
        guard let seconds = string(value).flatMap({ Int($0) }), seconds > 946_684_800 else { return nil }
        let day = (seconds - 946_684_800) / 86_400
        return day < 65_536 ? day : nil
    }

    /// Some Xtream implementations expose either a single URL or an array.
    static func backdrop(_ value: Any?) -> URL? {
        if let string = value as? String { return IPTVURL.remoteImage(string) }
        return (value as? [Any])?.lazy.compactMap { IPTVURL.remoteImage($0 as? String) }.first
    }

    /// Providers return episodes either keyed by season or as a flat array.
    static func decodeSeasons(_ response: [String: Any], series: IPTVItem) -> [IPTVSeason] {
        // An episode that is empty or broken is left out, and no longer takes
        // its season with it.
        var entries: [(Int, [String: Any])] = []
        if let bySeason = response["episodes"] as? [String: Any] {
            for key in bySeason.keys.sorted() {
                for entry in rows(bySeason[key]) ?? [] {
                    let season = Int(key) ?? string(entry["season"]).flatMap(Int.init) ?? 0
                    entries.append((max(0, season), entry))
                }
            }
        } else if let list = response["episodes"] as? [Any] {
            for (index, value) in list.enumerated() {
                if let entry = value as? [String: Any] {
                    entries.append((max(0, string(entry["season"]).flatMap(Int.init) ?? 0), entry))
                } else {
                    entries += (rows(value) ?? []).map { (max(0, string($0["season"]).flatMap(Int.init) ?? index + 1), $0) }
                }
            }
        }
        var groups: [Int: [(number: Int, item: IPTVItem)]] = [:]
        // One name per season, shared by its episodes.
        var seasonNames: [Int: String] = [:]
        var seen = Set<String>()
        // The picture and the sound of each episode the provider describes.
        var technical: [Int: [String: [String]]] = [:]
        for (season, entry) in entries {
            guard let streamID = identifier(entry["id"]) ?? identifier(entry["episode_id"]) ?? identifier(entry["stream_id"]) else { continue }
            let id = "\(series.id):episode:\(streamID)"
            guard seen.insert(id).inserted else { continue }
            let number = string(entry["episode_num"]).flatMap(Int.init) ?? 0
            let rawTitle = (entry["title"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            // Its own name, without the name of the series and its place in
            // it, which many lists repeat in front of every episode.
            let own = TitleFacts.episodeTitle(rawTitle, series: series.name)
            let title = own.map(native) ?? (number > 0 ? "Épisode \(number)" : "Épisode")
            let name = number > 0 && own != nil ? "E\(number) · \(title)" : title
            let info = entry["info"] as? [String: Any]
            let facts = TitleFacts.technical(video: info?["video"], audio: info?["audio"])
            if !facts.isEmpty { technical[season, default: [:]][id] = facts }
            let group = seasonNames[season] ?? series.name + " · Saison \(season)"
            seasonNames[season] = group
            let item = IPTVItem(id: id, sourceID: series.sourceID, name: name,
                                group: group,
                                logoURL: IPTVURL.remoteImage(info?["movie_image"] as? String) ?? IPTVURL.remoteImage(entry["movie_image"] as? String) ?? IPTVURL.remoteImage(info?["cover"] as? String),
                                kind: .series, directURL: mediaURL(entry["direct_source"]) ?? mediaURL(info?["direct_source"]), xtreamStreamID: streamID,
                                fileExtension: sanitizedExtension(entry["container_extension"] as? String)
                                    ?? sanitizedExtension(info?["container_extension"] as? String),
                                backdropURL: Self.backdrop(info?["backdrop_path"]), details: Self.details(info ?? [:]).fillingMissing(from: Self.details(entry)), seasonNumber: season, episodeNumber: number > 0 ? number : nil)
            groups[season, default: []].append((number, item))
        }
        let described = seasonDetails(response["seasons"])
        return groups.keys.sorted().map { season in
            // Those without a number stay as the provider lists them: by their
            // identity, the tenth came before the second.
            let episodes = groups[season, default: []].enumerated().sorted { a, b in
                a.element.number != b.element.number ? a.element.number < b.element.number : a.offset < b.offset
            }.map(\.element.item)
            var result = IPTVSeason(number: season, episodes: episodes)
            if let known = described[season] {
                result.name = known.name
                result.overview = known.overview
                result.coverURL = known.cover
            }
            result.technical = technical[season] ?? [:]
            return result
        }
    }

    /// The seasons a provider describes in `get_series_info`: their name,
    /// their summary, their picture. The first description of a number wins.
    static func seasonDetails(_ raw: Any?) -> [Int: (name: String?, overview: String?, cover: URL?)] {
        var known: [Int: (name: String?, overview: String?, cover: URL?)] = [:]
        for case let season as [String: Any] in raw as? [Any] ?? [] {
            guard let number = (string(season["season_number"]) ?? string(season["season"])).flatMap({ Int($0) }),
                  number >= 0, known[number] == nil else { continue }
            func text(_ key: String) -> String? {
                guard let value = (season[key] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                      !value.isEmpty, !isNull(value) else { return nil }
                return native(capped(value))
            }
            known[number] = (text("name"), text("overview"),
                             IPTVURL.remoteImage(text("cover_big")) ?? IPTVURL.remoteImage(text("cover")))
        }
        return known
    }

    /// What the account says of its subscription: its end, its screens, a
    /// trial. Its name and its password are never read here.
    static func subscription(_ info: [String: Any]) -> IPTVSubscription? {
        let end = string(info["exp_date"]).flatMap { Double($0) }
        let subscription = IPTVSubscription(
            expires: end.flatMap { $0 > 946_684_800 && $0 < 32_503_680_000 ? Date(timeIntervalSince1970: $0) : nil },
            connections: string(info["max_connections"]).flatMap { Int($0) },
            isTrial: string(info["is_trial"]) == "1")
        return subscription.isEmpty ? nil : subscription
    }

    /// A short fact of a title as its provider writes it: nothing for an
    /// empty text, "0" or "null".
    private static func fact(_ raw: Any?) -> String? {
        guard let text = TitleFacts.clean(raw as? String), !isNull(text) else { return nil }
        return native(String(text.prefix(80)))
    }

    public static func streamURL(
        server: URL, username: String, password: String, item: IPTVItem,
        liveExtension: String = "m3u8", movieExtension: String? = nil
    ) -> URL? {
        guard !item.isSeriesCollection, let streamID = item.xtreamStreamID,
              let scheme = server.scheme?.lowercased(), scheme == "http" || scheme == "https" else { return nil }
        let ext = item.kind == .live ? (liveExtension == "ts" ? "ts" : "m3u8") : ((item.kind == .movie ? sanitizedExtension(movieExtension) : nil) ?? item.fileExtension ?? "mp4")
        var components = URLComponents(url: server, resolvingAgainstBaseURL: false)
        components?.query = nil
        components?.fragment = nil
        let currentPath = (components?.percentEncodedPath ?? "").trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        let parent = currentPath.hasSuffix("player_api.php")
            ? String(currentPath.dropLast("player_api.php".count)).trimmingCharacters(in: CharacterSet(charactersIn: "/"))
            : currentPath
        let allowed = CharacterSet.urlPathAllowed.subtracting(CharacterSet(charactersIn: "/?#%"))
        let route: String
        switch item.kind {
        case .live: route = "live"
        case .movie: route = "movie"
        case .series: route = "series"
        }
        let segments = [route, username, password, "\(streamID).\(ext)"]
        let encoded = segments.map { $0.addingPercentEncoding(withAllowedCharacters: allowed) ?? "" }
        components?.percentEncodedPath = "/" + ([parent].filter { !$0.isEmpty } + encoded).joined(separator: "/")
        return components?.url
    }

    private static func mediaURL(_ raw: Any?) -> URL? {
        guard let value = raw as? String else { return nil }
        return try? IPTVURL.validated(value)
    }

    private static let alphanumerics = CharacterSet.alphanumerics

    private static func sanitizedExtension(_ raw: String?) -> String? {
        guard let value = raw?.trimmingCharacters(in: .whitespacesAndNewlines),
              (2...6).contains(value.count), !isNull(value),
              value.unicodeScalars.allSatisfy({ alphanumerics.contains($0) }) else { return nil }
        return value.lowercased()
    }

    /// "null" in any case: four letters of ASCII, which no other text
    /// lowercases to. A longer value is never lowercased in full.
    private static func isNull(_ text: String) -> Bool {
        text.utf16.count == 4 && text.lowercased() == "null"
    }

    /// The first 4000 Characters: the whole text when it has no more UTF-16
    /// units than that, without walking its Characters.
    private static func capped(_ text: String) -> String {
        text.utf16.count <= 4000 ? text : String(text.prefix(4000))
    }

    /// A text as a native string of UTF-8. `JSONSerialization` gives the texts
    /// that hold more than ASCII in UTF-16: twice the size of an accented
    /// synopsis, and slow for Swift to read (the index folds every name). One
    /// copy in bulk is cheaper than reading them later: 0.7 µs for a synopsis
    /// of 600 accented characters on a Mac, where a copy through Swift took
    /// 9 µs and the `prefix(4000)` of the 0.9.9 took 32 µs.
    static func native(_ text: String) -> String {
        if text.utf8.withContiguousStorageIfAvailable({ _ in true }) == true { return text }
        #if canImport(Darwin)
        let bridged = text as NSString
        let length = bridged.length, size = bridged.lengthOfBytes(using: String.Encoding.utf8.rawValue)
        if size > 0 {
            let copy = String(unsafeUninitializedCapacity: size) { buffer in
                var used = 0
                let converted = bridged.getBytes(buffer.baseAddress, maxLength: size, usedLength: &used,
                                                 encoding: String.Encoding.utf8.rawValue, options: [],
                                                 range: NSRange(location: 0, length: length), remaining: nil)
                return converted ? used : 0
            }
            if copy.utf8.count == size { return copy }
        }
        #endif
        var copy = text
        copy.makeContiguousUTF8()
        return copy
    }

    // A JSON boolean must not take the place of stream 0 or 1.
    private static func identifier(_ raw: Any?) -> String? {
        if let text = raw as? String {
            let id = text.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !id.isEmpty, !isNull(id), !id.utf8.contains(0) else { return nil }
            return id
        }
        guard let number = raw as? NSNumber, CFGetTypeID(number) != CFBooleanGetTypeID() else { return nil }
        return number.stringValue
    }

    private static func string(_ any: Any?) -> String? {
        switch any {
        case let value as String: return value
        case let value as NSNumber: return value.stringValue
        default: return nil
        }
    }
}
