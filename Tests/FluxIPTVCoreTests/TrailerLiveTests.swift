import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import FluxIPTVCore

/// The questions of `TrailerSearch` asked for real, on demand only:
/// `FLUX_LIVE_TRAILERS=1 swift test --filter TrailerLiveTests`. It tells
/// what the archive and YouTube answer today for a few well-known films; a
/// continuous integration never runs it, and nothing depends on its answers.
final class TrailerLiveTests: XCTestCase {
    func testWhatTheSourcesAnswerToday() async throws {
        guard ProcessInfo.processInfo.environment["FLUX_LIVE_TRAILERS"] == "1" else {
            throw XCTSkip("Asks the network only when FLUX_LIVE_TRAILERS=1.")
        }
        let films: [(String, Int?)] = [
            ("FR - Oppenheimer (2023) 4K", 2023), ("Interstellar", 2014), ("The Matrix", 1999), ("Top Gun : Maverick (2022)", 2022),
            ("Dune", 2021), ("Avatar", 2009), ("Barbie", 2023), ("Inception", 2010), ("Intouchables", 2011),
            ("Le Fabuleux Destin d’Amélie Poulain", 2001), ("Titanic", 1997), ("Jurassic Park", 1993), ("Gladiator", 2000)
        ]
        var found = 0
        for (title, year) in films {
            guard let question = ArchiveTrailers.searchURL(title: title) else { print("LIVE \(title): no question"); continue }
            let (answer, _) = try await URLSession.shared.data(from: question)
            let candidates = ArchiveTrailers.candidates(in: answer)
            guard let chosen = ArchiveTrailers.choose(candidates, title: title, year: year, languages: ["fr", "en"]),
                  let files = ArchiveTrailers.filesURL(for: chosen) else {
                print("LIVE \(title): \(candidates.count) answers, none is its trailer")
                continue
            }
            let (list, _) = try await URLSession.shared.data(from: files)
            let stream = ArchiveTrailers.stream(in: list, identifier: chosen.identifier)
            if stream != nil { found += 1 }
            print("LIVE \(title): \(chosen.identifier) « \(chosen.title) » \(chosen.language ?? "?") → \(stream?.absoluteString ?? "no playable file")")
        }
        print("LIVE trailers found for \(found) of \(films.count) films")
        let present = try XCTUnwrap(YouTubeTrailer(videoID: "YoHD9XEInc0")), absent = try XCTUnwrap(YouTubeTrailer(videoID: "aaaaaaaaaaZ"))
        for video in [present, absent] {
            let (_, response) = try await URLSession.shared.data(from: YouTubeAvailability.checkURL(for: video))
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            print("LIVE YouTube \(video.videoID): HTTP \(status) → \(YouTubeAvailability.read(status: status))")
        }
    }
}
