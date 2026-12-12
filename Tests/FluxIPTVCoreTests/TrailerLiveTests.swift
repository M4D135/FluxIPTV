import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import FluxIPTVCore

/// The whole search asked for real, on demand only:
/// `FLUX_LIVE_TRAILERS=1 swift test --filter TrailerLiveTests`. It tells what
/// Wikidata, the store, the archive and YouTube answer today for twenty films
/// of real names, and how often each source answers, separately without a
/// YouTube ask (the store and the archive only) and with one — since the lot
/// YT (12/12) the Apple TV reads YouTube inside its fiche too. The questions
/// of the store are spaced out as iTunes asks — never more than fifteen a
/// minute (« Rate limit has been exceeded », Claude 7/12) — because a store
/// that no longer answers is the main cause on a television. A continuous
/// integration never runs it, and nothing depends on its answers.
final class TrailerLiveTests: XCTestCase {
    /// One question per host at a time, and at least a gap between two of
    /// them: the store of Apple asks for spacing, the others are read with
    /// calm. The slot is taken before the wait, so two questions asked at the
    /// same moment leave one after the other.
    private actor Pacer {
        private var next: [String: Date] = [:]
        private let gaps: [String: TimeInterval] = ["itunes.apple.com": 4.5]
        func wait(for url: URL) async {
            let host = url.host ?? ""
            let gap = gaps[host] ?? 0.8
            let start = max(Date(), next[host] ?? .distantPast)
            next[host] = start.addingTimeInterval(gap)
            let delay = start.timeIntervalSinceNow
            if delay > 0 { try? await Task.sleep(nanoseconds: UInt64(delay * 1_000_000_000)) }
        }
    }

    /// What a candidate comes from, for the tally of the sources.
    private func source(of candidate: TrailerCandidate) -> String {
        guard let route = candidate.route else { return "?" }
        if case .youtube = route { return "youtube" }
        if case .native(let url) = route { return url.host?.contains("archive.org") == true ? "archive" : "store" }
        return "?"
    }

    func testWhatTheSourcesAnswerToday() async throws {
        guard ProcessInfo.processInfo.environment["FLUX_LIVE_TRAILERS"] == "1" else {
            throw XCTSkip("Asks the network only when FLUX_LIVE_TRAILERS=1.")
        }
        let films: [(String, Int?)] = [
            ("FR - Oppenheimer (2023) 4K", 2023), ("Interstellar", 2014), ("Matrix", 1999), ("Top Gun : Maverick (2022)", 2022),
            ("Dune : Deuxième partie", 2024), ("Avatar : La Voie de l'eau", 2022), ("Barbie", 2023), ("Inception", 2010), ("Intouchables", 2011),
            ("Le Fabuleux Destin d’Amélie Poulain", 2001), ("Titanic", 1997), ("Vice-versa 2", 2024), ("Gladiator II", 2024), ("Joker", 2019),
            ("Le Roi Lion", 2019), ("Parasite", 2019), ("Superman", 2025), ("F1", 2025), ("The Substance", 2024), ("Le Comte de Monte-Cristo", 2024)
        ]
        let pacer = Pacer()
        let lookup = TrailerLookup { url in
            await pacer.wait(for: url)
            guard let (data, response) = try? await URLSession.shared.data(from: url),
                  let status = (response as? HTTPURLResponse)?.statusCode else { return nil }
            return (status, data)
        }
        var streams = 0, videos = 0
        var sources: [String: Int] = [:]
        for (title, year) in films {
            let begun = Date()
            let film = TrailerFilm(name: title, year: year)
            guard let result = await lookup.search(film, interface: "fr", playsYouTube: true) else {
                print("LIVE \(title): the network did not answer"); continue
            }
            let plan = TrailerPlan(provider: .unavailable, originalLanguage: result.originalLanguage, found: result.found)
            let withoutYouTube = plan.routes(playsYouTube: false, interface: "fr"), withYouTube = plan.routes(playsYouTube: true, interface: "fr")
            if !withoutYouTube.isEmpty { streams += 1 }
            if !withYouTube.isEmpty { videos += 1 }
            for kind in Set(result.found.map { source(of: $0) }) { sources[kind, default: 0] += 1 }
            print(String(format: "LIVE %@ [%@] %.1f s: sans YouTube %@, avec %@ — %@", title, result.originalLanguage ?? "?",
                         Date().timeIntervalSince(begun), withoutYouTube.isEmpty ? "rien" : "oui", withYouTube.isEmpty ? "rien" : "oui",
                         result.found.map { "\(source(of: $0)):\($0.speech)" }.joined(separator: " ; ")))
        }
        print("LIVE sans YouTube, une bande-annonce pour \(streams) films sur \(films.count) ; avec YouTube, pour \(videos)")
        print("LIVE sources qui ont répondu, par film: \(sources.sorted { $0.key < $1.key }.map { "\($0.key) \($0.value)" }.joined(separator: ", "))")
        print("LIVE TMDB: pas de clé — David crée la sienne, la source reste éteinte tant qu'il n'y a pas de clé.")
        let present = try XCTUnwrap(YouTubeTrailer(videoID: "YoHD9XEInc0")), absent = try XCTUnwrap(YouTubeTrailer(videoID: "aaaaaaaaaaZ"))
        for video in [present, absent] { print("LIVE YouTube \(video.videoID): \(String(describing: await lookup.youtube(video)))") }
    }
}