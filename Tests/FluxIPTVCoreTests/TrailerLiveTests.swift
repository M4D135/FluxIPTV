import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import FluxIPTVCore

/// The whole search asked for real, on demand only:
/// `FLUX_LIVE_TRAILERS=1 swift test --filter TrailerLiveTests`. It tells what
/// Wikidata, the archive and YouTube answer today for a few well-known films;
/// a continuous integration never runs it, and nothing depends on its answers.
final class TrailerLiveTests: XCTestCase {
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
        let lookup = TrailerLookup { url in
            guard let (data, response) = try? await URLSession.shared.data(from: url),
                  let status = (response as? HTTPURLResponse)?.statusCode else { return nil }
            return (status, data)
        }
        var streams = 0, videos = 0
        for (title, year) in films {
            let begun = Date()
            let film = TrailerFilm(name: title, year: year)
            guard let result = await lookup.search(film, interface: "fr", playsYouTube: true) else { print("LIVE \(title): the network did not answer"); continue }
            let plan = TrailerPlan(provider: .unavailable, originalLanguage: result.originalLanguage, found: result.found)
            let onTelevision = plan.routes(playsYouTube: false, interface: "fr"), elsewhere = plan.routes(playsYouTube: true, interface: "fr")
            if !onTelevision.isEmpty { streams += 1 }
            if !elsewhere.isEmpty { videos += 1 }
            print(String(format: "LIVE %@ [%@] %.1f s: %@", title, result.originalLanguage ?? "?", Date().timeIntervalSince(begun),
                         result.found.map { "\($0.speech) \($0.route.map { "\($0)" } ?? "?")" }.joined(separator: " ; ")))
            try await Task.sleep(nanoseconds: 1_000_000_000)
        }
        print("LIVE a television has a trailer for \(streams) of \(films.count) films, the other devices for \(videos)")
        let present = try XCTUnwrap(YouTubeTrailer(videoID: "YoHD9XEInc0")), absent = try XCTUnwrap(YouTubeTrailer(videoID: "aaaaaaaaaaZ"))
        for video in [present, absent] { print("LIVE YouTube \(video.videoID): \(String(describing: await lookup.youtube(video)))") }
    }
}
