import Foundation

/// The whole search for the trailers of one film: which film it is, then what
/// is kept of it on YouTube, in the iTunes Store of the country of the
/// interface, and by the Internet Archive. `fetch` is the only
/// way out: it answers the status and the body of an address, or nothing when
/// the network does not.
public struct TrailerLookup: Sendable {
    public typealias Fetch = @Sendable (URL) async -> (status: Int, data: Data)?

    public struct Result: Codable, Equatable, Sendable {
        public var originalLanguage: String?
        public var found: [TrailerCandidate]
        public init(originalLanguage: String? = nil, found: [TrailerCandidate] = []) {
            self.originalLanguage = originalLanguage; self.found = found
        }
    }

    private let fetch: Fetch
    public init(fetch: @escaping Fetch) { self.fetch = fetch }

    /// What the network answered, and whether it answered everything it was asked.
    private struct Answer<Value: Sendable>: Sendable {
        var value: Value
        var whole: Bool
    }

    /// Nil when the network did not answer: such a film is asked for again.
    /// `tmdbKey` is the free key of The Movie Database the user keeps in the
    /// private storage; without it, and without the number of the film, that
    /// source is not asked (David, 7/12).
    public func search(_ film: TrailerFilm, interface: String, playsYouTube: Bool, tmdbKey: String? = nil) async -> Result? {
        let name = TrailerTitleMatch.readableName(ofCatalogueName: film.name)
        guard !name.isEmpty else { return nil }
        // A series bears one trailer for the whole series, never one per episode
        // (« pas pour chaque episode, juste pour chaque serie », David, 10/12).
        // Wikidata knows it as a series, never a film of the same name; TMDB with
        // the key of the user files its trailers under its number. The store and
        // the archive keep films. A television that plays no YouTube is not asked.
        if film.series {
            guard playsYouTube else { return Result(originalLanguage: nil, found: []) }
            let identity = await identify(film, name: name, interface: interface)
            let original = identity.value?.originalLanguage
            var tmdbOriginal: String?
            var found: [TrailerCandidate] = []
            if let key = tmdbKey, let number = film.tmdbID, let url = TMDBTrailers.seriesURL(id: number, key: key),
               let data = await body(url) {
                tmdbOriginal = TMDBTrailers.originalLanguage(in: data)
                found += Array(TMDBTrailers.candidates(TMDBTrailers.videos(in: data), interface: interface, original: tmdbOriginal).prefix(4))
            }
            if let filed = identity.value?.videos {
                found += await filedVideos(filed, interface: interface, original: original)
            }
            guard !found.isEmpty || identity.whole else { return nil }
            return Result(originalLanguage: original ?? tmdbOriginal, found: found)
        }
        async let store = storeExcerpts(film, interface: interface)
        let identity = await identify(film, name: name, interface: interface)
        let original = identity.value?.originalLanguage
        var titles = [name]
        for title in [film.originalTitle].compactMap({ $0 }) + (identity.value?.titles ?? []) where !titles.contains(title) { titles.append(title) }
        let names = titles
        async let streams = archived(titles: names, year: film.year, interface: interface, original: original)
        async let tmdb = tmdbTrailers(film, key: tmdbKey, interface: interface, original: original, playsYouTube: playsYouTube)
        var found: [TrailerCandidate] = []
        // TMDB first: it files the trailers under the number of the film, in
        // the language the fiche asks for.
        found += await tmdb
        let storeAnswer = await store
        found += storeAnswer.value
        if playsYouTube, let filed = identity.value?.videos {
            found += await filedVideos(filed, interface: interface, original: original)
        }
        let archive = await streams
        found += archive.value
        guard !found.isEmpty || (identity.whole && archive.whole && storeAnswer.whole) else { return nil }
        return Result(originalLanguage: original, found: found)
    }

    /// The trailers TMDB files under the film, when the user gave its key and
    /// the provider gave its number. Its videos are keys of YouTube: a
    /// television that plays none is not asked. A question that fails changes
    /// nothing: the other sources answer as before.
    private func tmdbTrailers(_ film: TrailerFilm, key: String?, interface: String, original: String?,
                              playsYouTube: Bool) async -> [TrailerCandidate] {
        guard playsYouTube, let key, let number = film.tmdbID,
              let url = TMDBTrailers.searchURL(id: number, key: key, series: film.series) else { return [] }
        guard let data = await body(url) else { return [] }
        return Array(TMDBTrailers.candidates(TMDBTrailers.videos(in: data), interface: interface, original: original).prefix(4))
    }

    /// What YouTube says of a video. Nil when nothing can be concluded.
    public func youtube(_ video: YouTubeTrailer) async -> YouTubeVideo? {
        guard let answer = await fetch(YouTubeAvailability.checkURL(for: video)) else { return nil }
        let told = YouTubeVideo(status: answer.status, data: answer.data)
        return told.availability == .unknown ? nil : told
    }

    private func body(_ url: URL?) async -> Data? {
        guard let url, let answer = await fetch(url), answer.status == 200 else { return nil }
        return answer.data
    }

    // MARK: Wikidata

    private func identify(_ film: TrailerFilm, name: String, interface: String) async -> Answer<FilmIdentity?> {
        if let number = film.tmdbID {
            let exact = await choose(WikidataFilms.identifierSearchURL(tmdb: number, series: film.series), film, name: name, interface: interface, trusted: true)
            if let film = exact.value { return Answer(value: film.film, whole: true) }
        }
        let named = await choose(WikidataFilms.nameSearchURL(name: name, language: interface), film, name: name, interface: interface)
        if let film = named.value, film.sure { return Answer(value: film.film, whole: true) }
        // A name the first search does not complete, or another film of that name.
        let worded = await choose(WikidataFilms.textSearchURL(name: name, series: film.series), film, name: name, interface: interface)
        if let film = worded.value, film.sure || named.value == nil { return Answer(value: film.film, whole: true) }
        return Answer(value: named.value?.film, whole: named.whole && worded.whole)
    }

    private func choose(_ search: URL?, _ film: TrailerFilm, name: String, interface: String,
                        trusted: Bool = false) async -> Answer<(film: FilmIdentity, sure: Bool)?> {
        guard let found = await body(search) else { return Answer(value: nil, whole: false) }
        let identifiers = WikidataFilms.identifiers(in: found)
        guard !identifiers.isEmpty else { return Answer(value: nil, whole: true) }
        guard let items = await body(WikidataFilms.entitiesURL(identifiers: identifiers, language: interface)) else { return Answer(value: nil, whole: false) }
        let names = [name, film.originalTitle].compactMap { $0 }
        return Answer(value: WikidataFilms.choose(in: items, identifiers: identifiers, names: names, year: film.year, trusted: trusted, series: film.series),
                      whole: true)
    }

    /// The videos filed under the film that are on line and say they are
    /// trailers: the same list also holds songs, and the film YouTube sells.
    private func filedVideos(_ filed: [FilmIdentity.Video], interface: String, original: String?) async -> [TrailerCandidate] {
        // Nothing is asked of a video filed in a third language.
        let asked = filed.filter { video in
            guard let language = video.language else { return true }
            return TrailerSpeech.spoken(language).rank(interface: interface, original: original) <= TrailerSpeech.farthestLookedUp
        }
        return await withTaskGroup(of: (Int, TrailerCandidate)?.self) { group in
            for (position, video) in asked.prefix(4).enumerated() {
                guard let trailer = YouTubeTrailer(videoID: video.id) else { continue }
                group.addTask {
                    guard let answer = await youtube(trailer), answer.isATrailer else { return nil }
                    var speech = answer.speech ?? .original
                    if speech == .original, let language = video.language { speech = .spoken(language) }
                    return (position, TrailerCandidate(video: trailer, speech: speech))
                }
            }
            var kept: [(Int, TrailerCandidate)] = []
            for await candidate in group { if let candidate { kept.append(candidate) } }
            return kept.sorted { $0.0 < $1.0 }.map(\.1)
        }
    }

    // MARK: iTunes Store

    /// The excerpt of the iTunes Store of the country of the interface, then
    /// of the US store for the version of the film (« oui plusieurs fallback
    /// si besoin » (David, 4/12)). The store of the country of the interface
    /// keeps the trailer of that country, and its excerpt speaks the
    /// language of the interface; the US store answers the version of the
    /// film, and only when the local one keeps none. The title without its
    /// subtitle is the last attempt. Only the title and the country leave the
    /// device.
    private func storeExcerpts(_ film: TrailerFilm, interface: String) async -> Answer<[TrailerCandidate]> {
        let queries = TrailerStoreSearch.queries(for: film)
        guard let first = queries.first else { return Answer(value: [], whole: false) }
        let country = TrailerStoreSearch.country(interface: interface)
        let own = queries.count > 1 ? queries[1] : first
        let speech: TrailerSpeech = TrailerStoreSearch.speaksTheInterface(interface: interface) ? .spoken(interface) : .original
        async let home = storeExcerpt(first, country, queries: queries, year: film.year)
        async let abroad = own == first && country == "US" ? nil : storeExcerpt(own, "US", queries: queries, year: film.year)
        let homeAnswer = await home
        let abroadAnswer = await abroad
        var whole = homeAnswer.whole && (abroadAnswer?.whole ?? true)
        if let item = homeAnswer.value {
            return Answer(value: [TrailerCandidate(stream: item.previewURL, speech: speech)], whole: whole)
        }
        if let item = abroadAnswer?.value {
            return Answer(value: [TrailerCandidate(stream: item.previewURL, speech: .original)], whole: whole)
        }
        guard queries.count > 2 else { return Answer(value: [], whole: whole) }
        async let retryHome = storeExcerpt(queries[2], country, queries: queries, year: film.year)
        async let retryAbroad = storeExcerpt(queries[2], "US", queries: queries, year: film.year)
        let retryHomeAnswer = await retryHome
        let retryAbroadAnswer = await retryAbroad
        whole = whole && retryHomeAnswer.whole && retryAbroadAnswer.whole
        if let item = retryHomeAnswer.value {
            return Answer(value: [TrailerCandidate(stream: item.previewURL, speech: speech)], whole: whole)
        }
        if let item = retryAbroadAnswer.value {
            return Answer(value: [TrailerCandidate(stream: item.previewURL, speech: .original)], whole: whole)
        }
        return Answer(value: [], whole: whole)
    }

    private func storeExcerpt(_ term: String, _ country: String, queries: [String], year: Int?) async -> Answer<TrailerStoreSearch.Item?> {
        guard let url = TrailerStoreSearch.searchURL(term: term, country: country) else { return Answer(value: nil, whole: false) }
        guard let data = await body(url) else { return Answer(value: nil, whole: false) }
        return Answer(value: TrailerStoreSearch.excerpt(in: TrailerStoreSearch.items(in: data),
                                                        titles: TrailerStoreSearch.accepted(queries, year: year), year: year), whole: true)
    }

    // MARK: Internet Archive

    private func archived(titles: [String], year: Int?, interface: String, original: String?) async -> Answer<[TrailerCandidate]> {
        guard let answer = await body(ArchiveTrailers.searchURL(titles: titles)) else { return Answer(value: [], whole: false) }
        var chosen = ArchiveTrailers.ranked(ArchiveTrailers.candidates(in: answer), titles: titles, year: year, interface: interface, original: original)
        var whole = true
        if chosen.isEmpty, year != nil {
            if let wider = await body(ArchiveTrailers.searchURL(titles: titles, everywhere: true)) {
                chosen = ArchiveTrailers.ranked(ArchiveTrailers.candidates(in: wider), titles: titles, year: year, interface: interface, original: original, anyVideo: true)
            } else { whole = false }
        }
        var found: [TrailerCandidate] = []
        for candidate in chosen.prefix(4) {
            guard let list = await body(ArchiveTrailers.filesURL(for: candidate)) else { whole = false; continue }
            guard let stream = ArchiveTrailers.stream(in: list, identifier: candidate.identifier) else { continue }
            found.append(TrailerCandidate(stream: stream, speech: ArchiveTrailers.speech(of: candidate)))
            // The best one, and another for when it does not answer.
            if found.count == 2 { break }
        }
        return Answer(value: found, whole: whole)
    }
}
