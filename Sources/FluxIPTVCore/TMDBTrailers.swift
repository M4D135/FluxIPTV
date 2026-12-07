import Foundation

/// The trailers The Movie Database files under a film, by its public number:
/// « on reouve jamais les banndes annonce, c relou » (David, 7/12). IMDb has
/// no free API and forbids reading its pages, but TMDB answers with a free key
/// the user creates. Nothing here opens a connection, and the key never leaves
/// the device but as the question of TMDB itself; it is never written to a log
/// nor to the repository. A video is kept only when it plays inside the
/// application (a key of YouTube, never an extracted stream), when its type
/// says it is a trailer or a teaser, and when it speaks the language of the
/// interface or that of the film — never a third language.
public enum TMDBTrailers {
    /// A video TMDB files under a film.
    public struct Video: Equatable, Sendable {
        /// Its key at YouTube, which the application plays inside the fiche.
        public let id: String
        /// What TMDB calls it: "Trailer", "Teaser", "Clip", …
        public let type: String
        /// The language it speaks, in the two letters TMDB writes.
        public let language: String?
        public let name: String

        public init(id: String, type: String, language: String?, name: String) {
            self.id = id; self.type = type; self.language = language; self.name = name
        }
    }

    /// The question of TMDB for one film. Nil when the number is not a film
    /// number or the key is empty: without both, nothing is asked, and the
    /// source stays off (David, 7/12).
    public static func searchURL(movieID: String, key: String) -> URL? {
        guard !movieID.isEmpty, movieID.utf8.allSatisfy({ (48...57).contains($0) }),
              !key.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
              var components = URLComponents(string: "https://api.themoviedb.org/3/movie/\(movieID)/videos") else { return nil }
        components.queryItems = [URLQueryItem(name: "api_key", value: key)]
        return components.url
    }

    /// Every video TMDB files under the film, whatever its type and its site:
    /// the choice comes after, in `candidates`.
    public static func videos(in data: Data) -> [Video] {
        guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let results = root["results"] as? [[String: Any]] else { return [] }
        return results.compactMap { result in
            guard let id = result["key"] as? String, !id.isEmpty,
                  let type = result["type"] as? String else { return nil }
            let language = (result["iso_639_1"] as? String)?.lowercased()
            return Video(id: id, type: type,
                         language: language.flatMap { $0.utf8.count == 2 ? $0 : nil },
                         name: result["name"] as? String ?? "")
        }
    }

    /// What a fiche can play of those videos, the best first: a video that
    /// speaks the language of the interface, then that of the film, never a
    /// third one; a trailer before its teaser. Only the keys of YouTube are
    /// kept — the application plays them inside the fiche, and never extracts
    /// a stream (« pas d'extraction de flux YouTube », David, 7/12).
    public static func candidates(_ videos: [Video], interface: String, original: String?) -> [TrailerCandidate] {
        var kept: [(rank: Int, id: String, candidate: TrailerCandidate)] = []
        for video in videos {
            guard let trailer = YouTubeTrailer(videoID: video.id) else { continue }
            var rank: Int
            if let language = video.language {
                if language == interface { rank = 0 }
                else if let original, language == original { rank = 1 }
                else { continue }
            } else {
                rank = 2
            }
            switch video.type {
            case "Trailer": break
            case "Teaser": rank += 50
            default: continue
            }
            guard !kept.contains(where: { $0.id == trailer.videoID }) else { continue }
            kept.append((rank, trailer.videoID, TrailerCandidate(video: trailer, speech: video.language.map { .spoken($0) } ?? .original)))
        }
        return kept.sorted { $0.rank < $1.rank }.map(\.candidate)
    }
}